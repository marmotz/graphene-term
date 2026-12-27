//! The [`messages!`] macro, which declares the messages of a domain: each variant next
//! to its fields and its Fluent identifier.

use fluent_bundle::FluentValue;

/// A field of a message, passed to Fluent as the argument of the same name.
pub(super) trait FluentArg {
    fn to_fluent(&self) -> FluentValue<'_>;
}

impl FluentArg for String {
    fn to_fluent(&self) -> FluentValue<'_> {
        self.as_str().into()
    }
}

macro_rules! number_args {
    ($($number:ty),*) => {
        $(impl FluentArg for $number {
            fn to_fluent(&self) -> FluentValue<'_> {
                (*self).into()
            }
        })*
    };
}
number_args!(usize, u32, u64, i32, i64, f64);

/// Declares the enum of the messages of a domain and its `fluent` method, which gives
/// the Fluent identifier of a message and sets its arguments.
///
/// ```text
/// messages! {
///     pub enum DomainMsg {
///         // Nothing to pass.
///         Title => "domain-title",
///         // Each field is the Fluent argument of the same name.
///         Sent { number: usize } => "domain-sent",
///         // The identifier or the arguments are computed: the function is called
///         // with the values, then the arguments.
///         Failed(failure: Failure) => failed,
///         Ended { exit: Exit, name: String } => ended,
///     }
/// }
///
/// fn failed<'a>(failure: &'a Failure, args: &mut FluentArgs<'a>) -> &'static str
/// fn ended<'a>(exit: &'a Exit, name: &'a String, args: &mut FluentArgs<'a>) -> &'static str
/// ```
///
/// The enum derives `Debug`, `Clone` and `PartialEq`; other derives are written before
/// it. In test builds it also gets `VARIANT_COUNT` and `variant_index`, with which the
/// tests of the domain check that they cover every variant.
macro_rules! messages {
    (
        $(#[$meta:meta])*
        $visibility:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident
                $({ $($field:ident: $field_type:ty),+ $(,)? })?
                $(($value:ident: $value_type:ty))?
                => $target:tt
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $visibility enum $name {
            $(
                $(#[$variant_meta])*
                $variant $({ $($field: $field_type),+ })? $(($value_type))?,
            )+
        }

        impl $name {
            /// Fluent identifier of the message, its arguments set in `args`.
            pub(super) fn fluent<'a>(
                &'a self,
                args: &mut ::fluent_bundle::FluentArgs<'a>,
            ) -> &'static str {
                match self {
                    $(
                        Self::$variant $({ $($field),+ })? $(($value))? => messages!(
                            @id $target, args, [$($($field)+)?] [$($value)?]
                        ),
                    )+
                }
            }

            /// The number of variants.
            #[cfg(test)]
            pub(super) const VARIANT_COUNT: usize = [$(stringify!($variant)),+].len();

            /// Position of the variant in the declaration.
            #[cfg(test)]
            pub(super) fn variant_index(&self) -> usize {
                enum Index {
                    $($variant),+
                }
                match self {
                    $(Self::$variant { .. } => Index::$variant as usize,)+
                }
            }
        }
    };
    (@id $id:literal, $args:ident, [$($field:ident)*] []) => {{
        $($args.set(
            stringify!($field),
            $crate::i18n::macros::FluentArg::to_fluent($field),
        );)*
        $id
    }};
    (@id $function:ident, $args:ident, [$($field:ident)*] [$($value:ident)?]) => {
        $function($($field,)* $($value,)? $args)
    };
}
