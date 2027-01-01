use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, TokenStreamExt, format_ident, quote};
use syn::{Expr, Ident, Token, buffer::Cursor, parse::ParseBuffer};

use super::OutputType;

pub enum InterpolatedValue {
    // form t!(i18n, key, count)
    Var {
        key: Ident,
        binding: Ident,
    },
    // form t!(i18n, key, count = ..)
    AssignedVar {
        key: Ident,
        value: Expr,
    },
    // form t!(i18n, key, <count>)
    Comp {
        key: Ident,
        binding: Ident,
    },
    // form t!(i18n, key, <count> = ..)
    AssignedComp {
        key: Ident,
        value: Expr,
    },
    // form t!(i18n, key, <count> = <count attrs...>)
    DirectComp {
        key: Ident,
        comp_name: Ident,
        attrs: TokenStream,
        self_closed: bool,
    },
}

fn check_component_end(input: Cursor) -> bool {
    // check for "/>" with either a ',' or end of stream after.
    let cursor = match input.punct() {
        Some((punct, cursor)) if punct.as_char() == '/' => cursor,
        _ => return false,
    };
    let cursor = match cursor.punct() {
        Some((punct, cursor)) if punct.as_char() == '>' => cursor,
        _ => return false,
    };
    match cursor.token_tree() {
        Some((TokenTree::Punct(punct), _)) if punct.as_char() == ',' => true,
        None => true,
        _ => false,
    }
}

fn parse_view_component(input: &ParseBuffer) -> syn::Result<(Ident, TokenStream)> {
    input.parse::<Token![<]>()?;
    let comp_name = input.parse()?;
    let mut attrs = TokenStream::new();
    while !check_component_end(input.cursor()) {
        let token = input.parse::<TokenTree>()?;
        attrs.append(token)
    }
    input.parse::<Token![/]>()?;
    input.parse::<Token![>]>()?;
    Ok((comp_name, attrs))
}

impl syn::parse::Parse for InterpolatedValue {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let is_comp = input.peek(Token![<]);
        if is_comp {
            input.parse::<Token![<]>()?;
        }

        let key = input.parse::<Ident>()?;

        let self_closed = if is_comp && input.peek(Token![/]) {
            input.parse::<Token![/]>()?;
            true
        } else {
            false
        };

        if is_comp {
            input.parse::<Token![>]>()?;
        }

        let value = if input.peek(Token![=]) {
            input.parse::<Token![=]>()?;
            if is_comp && input.peek(Token![<]) {
                let (comp_name, attrs) = input.call(parse_view_component)?;
                InterpolatedValue::DirectComp {
                    key,
                    comp_name,
                    attrs,
                    self_closed,
                }
            } else {
                let value = input.parse()?;
                if is_comp {
                    InterpolatedValue::AssignedComp { key, value }
                } else {
                    InterpolatedValue::AssignedVar { key, value }
                }
            }
        } else if is_comp {
            let binding = Self::binding_ident(&key, false);
            InterpolatedValue::Comp { key, binding }
        } else {
            let binding = Self::binding_ident(&key, true);
            InterpolatedValue::Var { key, binding }
        };
        Ok(value)
    }
}

impl InterpolatedValue {
    pub fn get_ident(&self) -> Option<&Ident> {
        match self {
            InterpolatedValue::Var { binding, .. } | InterpolatedValue::Comp { binding, .. } => {
                Some(binding)
            }
            InterpolatedValue::AssignedVar { .. }
            | InterpolatedValue::AssignedComp { .. }
            | InterpolatedValue::DirectComp { .. } => None,
        }
    }

    fn format_ident(ident: &Ident, variable: bool) -> Ident {
        if variable {
            format_ident!("var_{}", ident)
        } else {
            format_ident!("comp_{}", ident)
        }
    }

    fn binding_ident(ident: &Ident, variable: bool) -> Ident {
        if variable {
            format_ident!("__i18n_var_{}", ident, span = Span::mixed_site())
        } else {
            format_ident!("__i18n_comp_{}", ident, span = Span::mixed_site())
        }
    }

    pub fn param(&mut self, output_type: OutputType) -> (Ident, TokenStream) {
        match self {
            InterpolatedValue::Var { key, binding } => (binding.clone(), quote!(#key)),
            InterpolatedValue::Comp { key, binding } => (binding.clone(), quote!(#key)),
            InterpolatedValue::AssignedVar { key, value } => {
                let key = key.clone();
                let binding = Self::binding_ident(&key, true);
                let ts = match value {
                    Expr::Closure(closure)
                        if output_type == OutputType::View && closure.inputs.is_empty() =>
                    {
                        quote!(leptos_i18n::__private::share_fn(#closure))
                    }
                    _ => quote!(#value),
                };
                *self = InterpolatedValue::Var {
                    key,
                    binding: binding.clone(),
                };
                (binding, ts)
            }
            InterpolatedValue::AssignedComp { key, value } => {
                let key = key.clone();
                let binding = Self::binding_ident(&key, false);
                let ts = quote!(#value);
                *self = InterpolatedValue::Comp {
                    key,
                    binding: binding.clone(),
                };
                (binding, ts)
            }
            InterpolatedValue::DirectComp {
                key,
                comp_name,
                attrs,
                self_closed,
            } => {
                let ts = if *self_closed {
                    quote! {
                        move |__attrs: leptos_i18n::__private::Attributes| {
                            leptos::view! { <#comp_name {..__attrs} #attrs /> }
                        }
                    }
                } else {
                    quote! {
                        move |__children: leptos::children::ChildrenFn, __attrs: leptos_i18n::__private::Attributes| {
                            leptos::view! {
                                <#comp_name {..__attrs} #attrs>{move || __children()}</#comp_name>
                            }
                        }
                    }
                };
                let key = key.clone();
                let binding = Self::binding_ident(&key, false);
                *self = InterpolatedValue::Comp {
                    key,
                    binding: binding.clone(),
                };
                (binding, ts)
            }
        }
    }
}

impl ToTokens for InterpolatedValue {
    fn to_token_stream(&self) -> TokenStream {
        match self {
            InterpolatedValue::Var { key, binding } => {
                let var_ident = Self::format_ident(key, true);
                quote!(#var_ident(#binding))
            }
            InterpolatedValue::Comp { key, binding } => {
                let comp_ident = Self::format_ident(key, false);
                quote!(#comp_ident(#binding))
            }
            InterpolatedValue::AssignedVar { .. }
            | InterpolatedValue::AssignedComp { .. }
            | InterpolatedValue::DirectComp { .. } => {
                unreachable!(
                    "Assigned values should have been transformed to normal var in the param step"
                )
            }
        }
    }

    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        self.to_token_stream().to_tokens(tokens)
    }
}
