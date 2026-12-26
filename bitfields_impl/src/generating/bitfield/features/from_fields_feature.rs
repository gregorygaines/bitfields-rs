use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::generating::bitfield::feature::{Feature, FeaturePosition};
use crate::generating::bitfield::features::common::generator_helper::{
    generate_new_function_implementation_tokens, generate_setting_field_from_variable_tokens,
    get_function_modifier_tokens,
};
use crate::parsing::bitfields::bitfield::{Bitfield, Field};
use crate::parsing::common::to_tokens::ToTokens;

/// Generates positional field constructors (`from_fields` and
/// `checked_from_fields`).
pub struct FromFieldsFeature;

impl Feature for FromFieldsFeature {
    fn generate_feature(&self, bitfield: &Bitfield) -> TokenStream {
        Self::generate_from_fields_tokens(bitfield)
    }

    fn enabled(&self, bitfield: &Bitfield) -> bool {
        bitfield.arguments().generate_from_fields()
    }

    fn feature_position(&self) -> FeaturePosition {
        FeaturePosition::Inside
    }

    fn order_priority(&self) -> u32 {
        2
    }
}

impl FromFieldsFeature {
    /// Returns the fields included as positional parameters in declaration
    /// order: non-reserved, accessible (`rw`, `wo`, `ro`), and at least as
    /// visible as the bitfield struct itself.
    fn parameter_fields(bitfield: &Bitfield) -> Vec<Field> {
        let bitfield_visibility = bitfield.visibility();
        bitfield
            .fields()
            .into_iter()
            .filter(|field| {
                !field.is_reserved()
                    && (field.has_getter() || field.has_setter())
                    && field.visibility().is_at_least_as_visible_as(&bitfield_visibility)
            })
            .collect()
    }

    fn generate_from_fields_tokens(bitfield: &Bitfield) -> TokenStream {
        let fields = Self::parameter_fields(bitfield);
        let unchecked =
            Self::generate_constructor_tokens(bitfield, &fields, /* checked= */ false);
        let checked =
            Self::generate_constructor_tokens(bitfield, &fields, /* checked= */ true);

        quote! {
            #unchecked
            #checked
        }
    }

    fn generate_constructor_tokens(
        bitfield: &Bitfield,
        fields: &[Field],
        checked: bool,
    ) -> TokenStream {
        let visibility_tokens = bitfield.visibility().to_tokens();
        let function_modifier_tokens = get_function_modifier_tokens(bitfield);

        let params: Vec<TokenStream> = fields
            .iter()
            .map(|field| {
                let name = field.name_tokens();
                let ty = field.spanned_data_type_token().to_tokens();
                if field.has_default_value() {
                    quote! { #name: ::core::option::Option<#ty> }
                } else {
                    quote! { #name: #ty }
                }
            })
            .collect();

        // Save any parameter named `this` before declaring `let mut this = ...`.
        let shadow_guard = fields.iter().find(|field| field.name() == "this").map(|field| {
            let name = field.name_tokens();
            let saved = format_ident!("__bitfield_param_this");
            quote! { let #saved = #name; }
        });

        let init_tokens = if bitfield.arguments().generate_new() {
            if fields.is_empty() {
                quote! { let this = Self::new(); }
            } else {
                quote! { let mut this = Self::new(); }
            }
        } else {
            generate_new_function_implementation_tokens(
                bitfield, /* generate_setting_defaults= */ true,
                /* builder_caller= */ false, /* existing_bitfield= */ false,
            )
        };

        let set_fields: Vec<TokenStream> = fields
            .iter()
            .map(|field| Self::generate_set_param_field_tokens(bitfield, field, checked))
            .collect();

        if checked {
            quote! {
                #[doc = "Creates a new bitfield instance from field values. Fields with default values accept `Option` (`None` keeps the default, `Some(value)` overrides it). Returns an error if any provided value overflows its field bits."]
                #[allow(clippy::too_many_arguments)]
                #visibility_tokens #function_modifier_tokens fn checked_from_fields(#( #params ),*) -> ::core::result::Result<Self, &'static str> {
                    #shadow_guard
                    #init_tokens
                    #( #set_fields )*
                    ::core::result::Result::Ok(this)
                }
            }
        } else {
            quote! {
                #[doc = "Creates a new bitfield instance from field values. Fields with default values accept `Option` (`None` keeps the default, `Some(value)` overrides it)."]
                #[allow(clippy::too_many_arguments)]
                #visibility_tokens #function_modifier_tokens fn from_fields(#( #params ),*) -> Self {
                    #shadow_guard
                    #init_tokens
                    #( #set_fields )*
                    this
                }
            }
        }
    }

    fn generate_set_param_field_tokens(
        bitfield: &Bitfield,
        field: &Field,
        checked: bool,
    ) -> TokenStream {
        let arg_tokens = if field.name() == "this" {
            let saved = format_ident!("__bitfield_param_this");
            quote! { #saved }
        } else {
            field.name_tokens()
        };

        let value_tokens = if field.has_default_value() {
            let unwrapped = format_ident!("__bitfield_param_value");
            quote! { #unwrapped }
        } else {
            arg_tokens.clone()
        };

        let assign_tokens = if field.has_setter() {
            if checked {
                let checked_setter = field.checked_setter_ident_tokens();
                quote! {
                    match this.#checked_setter(#value_tokens) {
                        ::core::result::Result::Ok(()) => {},
                        ::core::result::Result::Err(e) => return ::core::result::Result::Err(e),
                    }
                }
            } else {
                let setter = field.setter_ident_tokens();
                quote! {
                    this.#setter(#value_tokens);
                }
            }
        } else {
            let set_logic = generate_setting_field_from_variable_tokens(
                bitfield, field, /* use_setter= */ false, /* cast_bits= */ true, checked,
                /* builder_caller= */ false,
            );
            quote! {
                {
                    let bits = #value_tokens;
                    #set_logic
                }
            }
        };

        if field.has_default_value() {
            quote! {
                if let ::core::option::Option::Some(#value_tokens) = #arg_tokens {
                    #assign_tokens
                }
            }
        } else {
            assign_tokens
        }
    }
}
