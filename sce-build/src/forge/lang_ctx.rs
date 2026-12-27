// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A type and a value as one target language spells them, the enums, records and
//! unions a document imports known.
//!
//! [`crate::forge::type_spelling`] and [`crate::forge::value_spelling`] spell what
//! no import has a part in.

use crate::forge::codegen_matrix::no_swift_emitter;
use crate::forge::error;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::expr::ExprTarget;
use crate::forge::import_context::{build_template_imports, EnumImport, EnumText, ImportContext};
use crate::forge::local_spelling::{
    c11_destination, c11_local_spelling, codec_field_decode_local, cpp_local_spelling,
    forge_local_id, go_local_spelling, kotlin_local_spelling, python_local_spelling,
    rust_local_spelling, swift_local_spelling, C11_OUT, GO_FORGE_RECEIVER,
};
use crate::forge::model::{ForgeField, SceType};
use crate::forge::type_spelling::{
    c_declaration, c_param_type, c_type, cpp_param_type, cpp_type, go_type, kotlin_type,
    optional_of, python_type, rust_param_type, rust_type, swift_type, IntCarrier,
};
use crate::forge::unit_names::{header_guard, to_upper_snake};
use crate::forge::value_spelling::{
    c_literal, cpp_literal, go_literal, kotlin_default, kotlin_literal, python_default,
    python_literal, rust_default, rust_literal, swift_literal, swift_zero_value,
};
use crate::letter_case;

/// The C11 struct a codec holds an entry that may be absent in, and what its
/// header declares for it first ([`LangCtx::c11_codec_optional`]).
pub struct C11Optional {
    /// `sce_optional_<elem>_t`, the type of the member.
    pub type_name: String,
    /// The declaration the header makes before the struct that holds the member,
    /// under the guard every unit that holds the same element shares. Empty for a
    /// number or a `bool`, which `sce/c/forge/optional.h` declares itself.
    pub declaration: String,
}

/// The optional value of the element `present`, held in the type `held` in C11,
/// and what the header declares first for it, with `alias` written before the
/// declaration where the element is an enum ([`LangCtx::c11_codec_optional`]).
pub fn c11_optional_declared(held: &str, present: &SceType, alias: &str) -> C11Optional {
    use crate::forge::static_lowering as lowering;
    let type_name = lowering::c11_optional_type(held)
        .expect("every element a codec holds has an optional type in C11");
    let declaration = lowering::target_for(crate::language::Language::C11)
        .and_then(|target| target.optional_def(held, present))
        .map(|declared| format!("{alias}{declared}"))
        .unwrap_or_default();
    C11Optional {
        type_name,
        declaration,
    }
}

impl C11Optional {
    /// The constructor of a present value, `sce_optional_<elem>_some(value)`.
    pub fn some(&self, value: &str) -> String {
        format!("{}_some({value})", self.type_name.trim_end_matches("_t"))
    }

    /// The constructor of the absent value, `sce_optional_<elem>_none()`.
    pub fn none(&self) -> String {
        format!("{}_none()", self.type_name.trim_end_matches("_t"))
    }
}

pub struct LangCtx {
    pub lang: crate::language::Language,
    /// Every enum this document imports, in this language's spelling.
    /// Empty for [`LangCtx::primitive`].
    enum_types: Vec<EnumImport>,
    /// Which constructor built this context — named in the panic when an
    /// enum reaches a context that was declared never to see one.
    pub origin: &'static str,
    /// The parameters a C11 algorithm is lent by a const pointer, by the names
    /// the document gives them (docs/adr/0175, D11): a record, a union and an
    /// optional record, each read where its caller holds it and never copied
    /// into the algorithm's frame ([`crate::forge::built_in_place::c11_lends`]). A read of one is spelled
    /// through the pointer ([`LangCtx::local_id`]). Empty on every other
    /// backend and for every other render.
    pub lent: std::collections::BTreeSet<String>,
    /// The locals a C11 algorithm builds where its caller's place stands from
    /// their declarations ([`crate::forge::built_in_place::c11_returned_in_place`], docs/adr/0175, D11): each
    /// is spelled as that place, `(*sce_out_)` ([`LangCtx::local_id`]), and
    /// is never declared. Empty on every other backend and for every other
    /// render.
    pub in_place: std::collections::BTreeSet<String>,
}

impl LangCtx {
    /// The language this context spells types in.
    pub fn language(&self) -> crate::language::Language {
        self.lang
    }

    /// A context for a render that meets a document's field types.
    ///
    /// Every enum import is resolved here, once, so every type question
    /// asked of this context afterwards can answer an alias.
    pub fn new(lang: crate::language::Language, imports: &[ImportContext]) -> Self {
        let enum_types = imports
            .iter()
            .filter(|imp| imp.kind == "enum")
            .map(|imp| {
                debug_assert!(
                    !imp.enum_qualified_type.is_empty(),
                    "enum import alias='{}' reached codegen with no qualified type — \
                     validate_and_enrich_imports must populate it first",
                    imp.alias,
                );
                EnumImport {
                    alias: imp.alias.clone(),
                    qualified: imp.enum_qualified_type.clone(),
                    snake: letter_case::to_snake_case(imp.enum_source_name.clone()),
                    is_open: imp.enum_is_open,
                    source_name: imp.enum_source_name.clone(),
                    // Empty when the caller built this import to ask a
                    // type question only — which is a legitimate way to
                    // build one, so the demand for a variant lives at
                    // the one place that needs it
                    // ([`enum_default_expr`](Self::enum_default_expr))
                    // rather than here.
                    first_variant: imp.enum_variants.first().cloned().unwrap_or_default(),
                    texts: imp.enum_texts.clone(),
                    carrier: imp.enum_underlying.clone(),
                }
            })
            .collect();
        Self {
            lang,
            enum_types,
            origin: "LangCtx::new",
            lent: std::collections::BTreeSet::new(),
            in_place: std::collections::BTreeSet::new(),
        }
    }

    /// This context, reading each of `names` through the const pointer a C11
    /// algorithm is lent it by ([`LangCtx::lent`]).
    pub fn lending(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.lent.extend(names);
        self
    }

    /// This context, spelling each of `names` as the place a C11 algorithm's
    /// caller hands it to write the value it returns in ([`LangCtx::in_place`]).
    pub fn building_in_place(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.in_place.extend(names);
        self
    }

    /// Whether the local `name` is built where the caller's place stands
    /// ([`LangCtx::in_place`]), and so is declared nowhere and returned by
    /// nothing more than the return itself.
    pub fn builds_in_place(&self, name: &str) -> bool {
        self.in_place.contains(name)
    }

    /// A context for a render whose types are primitive BY CONSTRUCTION —
    /// an enum's underlying integer, a statechart event payload (whose
    /// eligibility filter excludes enum fields), an algorithm's numeric
    /// signature.
    ///
    /// ⚠ The name is the claim. A caller choosing this over
    /// [`new`](Self::new) states that no enum can reach it, and an enum
    /// that does is a routing defect: it panics naming this constructor,
    /// which is where the wrong claim was made.
    pub fn primitive(lang: crate::language::Language) -> Self {
        Self {
            lang,
            enum_types: Vec::new(),
            origin: "LangCtx::primitive",
            lent: std::collections::BTreeSet::new(),
            in_place: std::collections::BTreeSet::new(),
        }
    }

    /// A context for the typed payload of a `sce-static` machine: its fields
    /// are primitive, or an enum the machine declares in its own unit
    /// ([`crate::forge::static_lowering::StaticEnumType`]) — the type a
    /// variable of that enum is held in, which the payload's field is too.
    ///
    /// The enum is not the enum document's own emission, so nothing here is
    /// read of it but the type's name: the field is lifted and written through
    /// the variants' declared names, which the payload builders spell.
    pub fn with_static_enums(
        lang: crate::language::Language,
        enums: &[crate::forge::static_lowering::StaticEnumType],
    ) -> Self {
        Self {
            lang,
            enum_types: enums
                .iter()
                .map(|e| EnumImport {
                    alias: e.alias.clone(),
                    qualified: e.ty.clone(),
                    snake: String::new(),
                    is_open: false,
                    source_name: String::new(),
                    first_variant: String::new(),
                    texts: Vec::new(),
                    carrier: None,
                })
                .collect(),
            origin: "LangCtx::with_static_enums",
            lent: std::collections::BTreeSet::new(),
            in_place: std::collections::BTreeSet::new(),
        }
    }

    /// This language's qualified type for an imported enum.
    pub fn enum_type(&self, alias: &str) -> &str {
        self.enum_types
            .iter()
            .find(|imported| imported.alias == alias)
            .map(|imported| imported.qualified.as_str())
            .unwrap_or_else(|| {
                // The parser's `read_type_attr` refuses an `enum:<alias>`
                // no `<sce:import kind="enum">` declares, so reaching here
                // means either that gate fired wrong or this context was
                // built without the document's imports.
                //
                // ⚠ The gate this comment used to name did not exist: a
                // field typed `enum:Nope` reached this panic from user
                // input, exit 101 on every backend (measured 2026-09-21).
                panic!(
                    "SceType::Enum(alias='{alias}') reached a context built by {} that \
                     does not carry it — either `read_type_attr` let an unresolved alias \
                     through, or this render built its context without the document's \
                     imports",
                    self.origin
                )
            })
    }

    /// The imported enum `alias` names, with everything a codec field of
    /// that type needs to reach its carrier.
    pub fn enum_import(&self, alias: &str) -> &EnumImport {
        let qualified = self.enum_type(alias);
        self.enum_types
            .iter()
            .find(|imported| imported.qualified == qualified)
            .expect("enum_type answered from this table")
    }

    /// `value` as the carrier the wire holds — the value itself for a
    /// scalar field, the enum's own conversion for an enum-typed one.
    pub fn codec_carrier_expr(&self, ty: &SceType, value: &str) -> String {
        let SceType::Enum(r) = ty else {
            return value.to_string();
        };
        let imported = self.enum_import(&r.alias);
        match self.lang {
            crate::language::Language::Rust | crate::language::Language::Python => {
                format!("{value}.to_underlying()")
            }
            crate::language::Language::Kotlin => format!("{value}.toUnderlying()"),
            crate::language::Language::Go => format!("{value}.ToUnderlying()"),
            // Qualified rather than left to argument-dependent lookup:
            // C++23 has a `std::to_underlying`, and a `using namespace std`
            // in a consumer's translation unit would make the call
            // ambiguous.
            crate::language::Language::Cpp => {
                let namespace = imported
                    .qualified
                    .rsplit_once("::")
                    .map_or("", |(namespace, _)| namespace);
                format!("{namespace}::to_underlying({value})")
            }
            crate::language::Language::C11 => {
                format!("{}_to_underlying({value})", imported.snake)
            }
            crate::language::Language::Swift => {
                format!("{}.toUnderlying({value})", imported.qualified)
            }
        }
    }

    /// The name of the enum's carrier-to-value conversion, as a template
    /// writes it before an argument list. A closed enum's answers whether
    /// the carrier is a value of the type at all, so each backend's decode
    /// wraps this call in its own way — which is why the call is handed
    /// over as a name rather than as a finished expression.
    /// Whether the enum `alias` names is an open set
    /// (`sce:strict-variants="false"`), whose conversion from its carrier is
    /// total rather than partial.
    pub fn enum_is_open(&self, alias: &str) -> bool {
        self.enum_import(alias).is_open
    }

    /// The text of each variant of the enum `alias` names and the carrier it
    /// stands for, in declaration order — the table a content-line codec reads
    /// and writes an enum entry by (docs/adr/0015).
    pub fn enum_texts(&self, alias: &str) -> &[EnumText] {
        &self.enum_import(alias).texts
    }

    /// This language's type for the carrier of the enum `alias` names, which a
    /// backend that holds a number read off a line at a width of its own converts
    /// to the enum through; `None` when the import carries no carrier.
    pub fn enum_carrier_type(&self, alias: &str) -> Option<String> {
        self.enum_import(alias)
            .carrier
            .as_ref()
            .map(|ty| self.type_name(ty).into_owned())
    }

    /// How many bits the carrier of a codec field of type `ty` has: the
    /// integer's own width, or an enum's carrier's. `None` for a type that is
    /// no integer, or an enum whose import carries no carrier.
    pub fn codec_carrier_bits(&self, ty: &SceType) -> Option<u32> {
        match ty {
            SceType::Enum(r) => self
                .enum_import(&r.alias)
                .carrier
                .as_ref()
                .and_then(SceType::int_bit_width),
            other => other.int_bit_width(),
        }
    }

    /// Whether the carrier of a codec field of type `ty` is a signed integer:
    /// the integer itself, or an enum's carrier. A backend whose bytes read as
    /// an unsigned number reinterprets the number as the signed type of its
    /// width where this holds.
    fn codec_carrier_signed(&self, ty: &SceType) -> bool {
        match ty {
            SceType::Enum(r) => self
                .enum_import(&r.alias)
                .carrier
                .as_ref()
                .is_some_and(SceType::is_signed),
            other => other.is_signed(),
        }
    }

    /// The integer a codec field of type `ty` holds its value in: the
    /// integer's own width and sign, or an enum's carrier's
    /// ([`IntCarrier`]). `None` for a type that is no integer, or an enum whose
    /// import carries no carrier.
    pub fn codec_int_carrier(&self, ty: &SceType) -> Option<IntCarrier> {
        self.codec_carrier_bits(ty).map(|bits| IntCarrier {
            bits,
            signed: self.codec_carrier_signed(ty),
        })
    }

    pub fn enum_from_underlying(&self, alias: &str) -> String {
        use crate::language::Language;
        let imported = self.enum_import(alias);
        let qualified = &imported.qualified;
        match self.lang {
            Language::Rust => format!("{qualified}::from_underlying"),
            Language::Python => format!("{qualified}.from_underlying"),
            Language::Kotlin => format!("{qualified}.fromUnderlying"),
            Language::Go => format!("{qualified}FromUnderlying"),
            Language::Cpp => {
                let namespace = qualified.rsplit_once("::").map_or("", |(ns, _)| ns);
                format!("{namespace}::from_underlying")
            }
            Language::C11 => format!("{}_from_underlying", imported.snake),
            // The unit's own conversion: the variant that declares the number, and `nil` for a
            // number no variant declares.
            Language::Swift => format!("{qualified}.fromUnderlying"),
        }
    }

    /// A value of the enum to start a holder at, for the backends whose
    /// codec struct spells a per-field default.
    ///
    /// The first variant the document declares. The carrier's zero is
    /// NOT that answer: a closed set does not hold a value it never
    /// declared, and a default that is outside the type is the same
    /// defect on the construction path that
    /// [`enum_from_underlying`](Self::enum_from_underlying) refuses on
    /// the decode path. Default construction exists so a holder can be
    /// initialized before a decode fills it, so any declared value
    /// serves and the first one is the one the document leads with.
    pub fn enum_default_expr(&self, alias: &str) -> String {
        let imported = self.enum_import(alias);
        assert!(
            !imported.first_variant.is_empty(),
            "asked for the default of enum alias '{alias}', whose import carries no \
             variants — `validate_and_enrich_imports` populates them, and \
             `validation/enum-no-variants` refuses a document that declares none",
        );
        crate::forge::enum_naming::variant_ref(
            self.lang,
            &imported.qualified,
            &imported.source_name,
            &imported.first_variant,
        )
    }

    /// The value a field of `ty` starts at, with an enum alias resolved
    /// through this document's imports.
    ///
    /// The three backends that spell a default for EVERY field call
    /// this. C++ spells one only for an enum-typed field — a brace init,
    /// because a value-initialized member would hold the carrier's zero —
    /// and C11 only on a gated field's absent branch; both ask
    /// [`enum_default_expr`](Self::enum_default_expr) directly. Go has
    /// only its language's zero value, which no emission can change.
    pub fn default_expr(&self, ty: &SceType) -> String {
        if let SceType::Enum(r) = ty {
            return self.enum_default_expr(&r.alias);
        }
        match self.lang {
            crate::language::Language::Kotlin => kotlin_default(ty).to_string(),
            crate::language::Language::Rust => rust_default(ty).to_string(),
            crate::language::Language::Python => python_default(ty).to_string(),
            crate::language::Language::Swift => swift_zero_value(ty).to_string(),
            other @ (crate::language::Language::Cpp
            | crate::language::Language::Go
            | crate::language::Language::C11) => unreachable!(
                "LangCtx::default_expr called for {other:?} — only the backends \
                 that spell a per-field default have one"
            ),
        }
    }

    /// The language-native type of `ty`, with an enum alias resolved
    /// through this document's imports.
    pub fn type_name(&self, ty: &SceType) -> std::borrow::Cow<'static, str> {
        if let SceType::Enum(r) = ty {
            return std::borrow::Cow::Owned(self.enum_type(&r.alias).to_string());
        }
        std::borrow::Cow::Borrowed(match self.lang {
            crate::language::Language::Cpp => cpp_type(ty),
            crate::language::Language::Kotlin => kotlin_type(ty),
            crate::language::Language::Rust => rust_type(ty),
            crate::language::Language::Go => go_type(ty),
            crate::language::Language::Python => python_type(ty),
            crate::language::Language::C11 => c_type(ty),
            crate::language::Language::Swift => swift_type(ty),
        })
    }

    /// The type of an optional value whose present value is of the type
    /// `present` spells in this language ([`optional_of`]).
    pub fn optional_of(&self, present: &str) -> Option<String> {
        optional_of(self.lang, present)
    }

    /// The type a CBOR or content-line codec holds an entry that may be absent
    /// in (an `optional<T>` entry, docs/adr/0055, section 8), over `present`, the
    /// type its present value is: [`Self::optional_of`], so a codec's entry is
    /// spelled as a statechart's variable of the same type is.
    ///
    /// A codec on C11 holds an entry that may be absent in the struct of its
    /// element, which is no wrap of the type of the present value and is declared
    /// beside what the element is held in ([`Self::c11_codec_optional`]), so it
    /// asks for none.
    pub fn codec_optional_of(&self, present: &str) -> String {
        self.optional_of(present).unwrap_or_else(|| {
            panic!(
                "a {:?} codec spells an entry that may be absent by its own convention, so it \
                 asks for no wrap of the type of the present value",
                self.lang
            )
        })
    }

    /// What a C11 codec names and declares for an entry or parameter that may be
    /// absent (docs/adr/0055, section 8): the struct `sce/c/forge/optional.h` declares
    /// for its element, which a statechart's variable of the same type is held in
    /// too, so a value read from a codec is taken whole by one. `present` is the
    /// type of the present value and `bound` the bytes a text or a byte string is
    /// held to (the buffer of its `sce:max-size`, or of its `sce:length`).
    ///
    /// A text is the buffer a text of that bound is held in everywhere else in C11
    /// (`sce_static_string_<bound>_t`), a byte string the buffer and the length it
    /// holds (`sce_static_bytes_<bound>_t`), and an enum the machine's own name for
    /// the document's type (`<document>_enum_t`), of which the codec declares the
    /// alias the machine would, since the unit that holds the type is the enum
    /// document's and a repeated typedef of one type is C11's own.
    pub fn c11_codec_optional(&self, present: &SceType, bound: Option<u32>) -> C11Optional {
        use crate::forge::static_lowering as lowering;
        debug_assert_eq!(self.lang, crate::language::Language::C11);
        let mut alias = String::new();
        let held = match present {
            SceType::String => lowering::c_string_storage_type(
                bound.expect("a C11 text entry carries its bound: its type or codec states one"),
            ),
            SceType::Bytes => lowering::c_bytes_storage_type(
                bound.expect("a C11 byte string entry carries its bound, as a text does"),
            ),
            SceType::Enum(r) => {
                let imported = self.enum_import(&r.alias);
                let held = format!("{}_enum_t", imported.snake);
                alias = format!("typedef {} {held};\n", imported.qualified);
                held
            }
            scalar => c_type(scalar).to_string(),
        };
        c11_optional_declared(&held, present, &alias)
    }

    /// Parameter type for function signatures (uses references/borrows for
    /// heap-allocated types in C++ and Rust).
    ///
    /// An enum is integer-backed in every backend, so it is passed by
    /// value like any other scalar — its parameter type is its type.
    pub fn param_type(&self, ty: &SceType) -> String {
        if matches!(ty, SceType::Enum(_)) {
            return self.type_name(ty).into_owned();
        }
        match self.lang {
            crate::language::Language::Cpp => cpp_param_type(ty),
            crate::language::Language::Rust => rust_param_type(ty),
            crate::language::Language::C11 => c_param_type(ty).to_string(),
            // A Swift parameter is a constant of its value type, a string's included.
            crate::language::Language::Kotlin
            | crate::language::Language::Go
            | crate::language::Language::Python
            | crate::language::Language::Swift => self.type_name(ty).into_owned(),
        }
    }

    /// Format a full parameter list string from fields.
    pub fn param_str(&self, fields: &[ForgeField]) -> String {
        self.param_str_reading(fields, |_| true)
    }

    /// [`param_str`](Self::param_str), with every parameter `reads` says
    /// the function does not read marked as unread on purpose — in the
    /// signature where the language has a way to say so.
    pub fn param_str_reading(&self, fields: &[ForgeField], reads: impl Fn(&str) -> bool) -> String {
        fields
            .iter()
            .map(|f| {
                let param = self.format_param(&f.id, &f.sce_type);
                if reads(&f.id) {
                    param
                } else {
                    format!("{}{param}", self.unread_param_prefix())
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// How a signature says a parameter is unread on purpose, written
    /// before it. Empty on Go and Python, which do not warn about one, and
    /// on C11, which has no such attribute before C23 and says it in the
    /// body instead (`(void)name;`, from the function's `unread` list).
    fn unread_param_prefix(&self) -> &'static str {
        match self.lang {
            crate::language::Language::Rust => "#[allow(unused_variables)] ",
            crate::language::Language::Cpp => "[[maybe_unused]] ",
            crate::language::Language::Kotlin => "@Suppress(\"UNUSED_PARAMETER\") ",
            // Swift does not warn about a parameter a function never reads.
            crate::language::Language::Go
            | crate::language::Language::Python
            | crate::language::Language::C11
            | crate::language::Language::Swift => "",
        }
    }

    /// Format a single parameter: handles language-specific id casing, type
    /// placement order, and reference/borrow semantics.
    ///
    /// ⚠ One placement rule. There used to be a second copy for the enum
    /// path, and the two had drifted: this one escaped a Go builtin name
    /// (`len`, `cap`) and the copy did not, so an enum parameter named
    /// `len` would have shadowed the builtin in the generated Go.
    pub fn format_param(&self, id: &str, ty: &SceType) -> String {
        self.place_param(id, &self.param_type(ty))
    }

    /// Place an already-rendered parameter type next to its name, in this
    /// language's order and identifier casing.
    ///
    /// Separate from [`format_param`](Self::format_param) only so a
    /// signature that overrides one type (an algorithm's zero-copy `bytes`
    /// view) still places it by the same rule — a second placement table
    /// is how the Go builtin escape went missing from one of them.
    pub fn place_param(&self, id: &str, ty: &str) -> String {
        match self.lang {
            crate::language::Language::Cpp => format!("{ty} {}", cpp_local_spelling(id)),
            crate::language::Language::Go => format!("{} {ty}", go_local_spelling(id)),
            crate::language::Language::C11 => c_declaration(ty, &c11_local_spelling(id)),
            crate::language::Language::Kotlin => {
                format!("{}: {ty}", kotlin_local_spelling(id))
            }
            crate::language::Language::Rust => {
                format!("{}: {ty}", rust_local_spelling(id))
            }
            crate::language::Language::Python => {
                format!("{}: {ty}", python_local_spelling(id))
            }
            // Unlabelled, so a caller passes the arguments in order, as on every
            // other backend: `DaysInMonth.daysInMonth(year, month)`.
            crate::language::Language::Swift => format!("_ {}: {ty}", swift_local_spelling(id)),
        }
    }

    /// Language-specific identifier for local variables / parameters, as a
    /// read of one spells it: a parameter a C11 algorithm is lent by a const
    /// pointer is read through it, `(*name)` ([`LangCtx::lent`]).
    pub fn local_id(&self, id: &str) -> String {
        if self.in_place.contains(id) {
            return c11_destination(C11_OUT);
        }
        let local = forge_local_id(id, self.lang);
        if self.lent.contains(id) {
            format!("(*{local})")
        } else {
            local
        }
    }

    pub fn template_ext(&self) -> &'static str {
        match self.lang {
            crate::language::Language::Cpp => "h",
            crate::language::Language::Kotlin => "kt",
            crate::language::Language::Rust => "rs",
            crate::language::Language::Go => "go",
            crate::language::Language::Python => "py",
            // C11 forge templates emit `.h` + `.c` pairs (RFC §synth-5-J-1).
            // The single-extension contract LangCtx assumes here is the
            // header — the M2+ lookup vertical slice will introduce a
            // companion `template_body_ext()` (or equivalent shape) for
            // the `.c` half. Until then this arm is unreachable because
            // generate_c11(...) does not exist.
            crate::language::Language::C11 => "h",
            crate::language::Language::Swift => "swift",
        }
    }

    pub fn expr_target(&self) -> ExprTarget {
        ExprTarget::of(self.lang)
    }

    /// Base context fields common to all kinds (guard, namespace, package).
    pub fn base_context(&self, name: &str) -> serde_json::Map<String, serde_json::Value> {
        let mut m = serde_json::Map::new();
        let struct_name = letter_case::to_pascal_case(name.to_string());
        m.insert("struct_name".into(), struct_name.clone().into());
        match self.lang {
            crate::language::Language::Cpp => {
                m.insert("guard".into(), header_guard(self.lang, name, "").into());
                m.insert("namespace".into(), struct_name.into());
            }
            crate::language::Language::Go => {
                m.insert(
                    "package".into(),
                    letter_case::to_snake_case(name.to_string()).into(),
                );
                m.insert("go_receiver".into(), GO_FORGE_RECEIVER.into());
            }
            crate::language::Language::Kotlin => {
                m.insert(
                    "package".into(),
                    letter_case::to_snake_case(name.to_string()).into(),
                );
            }
            crate::language::Language::C11 => {
                // C has no namespace concept: only the include guard, which
                // is apart from the C++ one of the same unit (header_guard).
                m.insert("guard".into(), header_guard(self.lang, name, "").into());
            }
            // A Swift unit's caseless enum is `struct_name`, which every unit has.
            crate::language::Language::Rust
            | crate::language::Language::Python
            | crate::language::Language::Swift => {}
        }
        m
    }

    /// Event name formatting per language convention.
    pub fn event_name(&self, s: &str) -> String {
        match self.lang {
            crate::language::Language::Go => letter_case::to_pascal_case(s.to_string()),
            crate::language::Language::Rust
            | crate::language::Language::Cpp
            | crate::language::Language::Kotlin
            | crate::language::Language::Python
            | crate::language::Language::C11 => to_upper_snake(s),
            // The case of the `Tag` enumeration nested in the observer's class, spelled as
            // a Swift enum spells its own (`enum_naming::variant_ident`).
            crate::language::Language::Swift => {
                crate::forge::enum_naming::variant_ident(crate::language::Language::Swift, "", s)
            }
        }
    }

    /// Build Go rename pairs for builtin-colliding identifiers.
    /// Returns empty vec for non-Go languages.
    pub fn go_rename_pairs<'a, I: Iterator<Item = &'a str>>(
        &self,
        ids: I,
    ) -> Vec<(String, String)> {
        if !matches!(self.lang, crate::language::Language::Go) {
            return Vec::new();
        }
        ids.map(|id| (id.to_string(), go_local_spelling(id)))
            .filter(|(f, t)| f != t)
            .collect()
    }

    /// Language-specific literal formatting for typed constant arrays.
    pub fn literal(&self, val: &str, ty: &SceType) -> String {
        match self.lang {
            crate::language::Language::Cpp => cpp_literal(val, ty),
            crate::language::Language::Kotlin => kotlin_literal(val, ty),
            crate::language::Language::Rust => rust_literal(val, ty),
            crate::language::Language::Go => go_literal(val, ty),
            crate::language::Language::Python => python_literal(val, ty),
            crate::language::Language::C11 => c_literal(val, ty),
            crate::language::Language::Swift => swift_literal(val, ty),
        }
    }

    /// A cell's first value — its field's `sce:initial` — as this language
    /// spells a constant of the field's type.
    ///
    /// ⚠ One renderer, and every arm reuses the spelling that already has an
    /// owner: an enum's variant through [`crate::forge::enum_naming`], a
    /// number through `NumericLiteral::to_source` and then [`Self::literal`]
    /// (so `0b101` reaches C11 as `5`, which it has a spelling for), a bool as
    /// the language's literal. `forge::retention` has already refused an
    /// initial value the type cannot hold, so none of these is asked to
    /// render one.
    ///
    /// ⚠⚠ A STRING is not rendered here. Its template writes the text inside
    /// a quoted literal, where `crate::literal_text` escapes it at the one door
    /// every string literal in generated source passes through; escaping it
    /// here as well would be a second encoder for the same bytes.
    pub fn initial_expr(&self, field: &ForgeField) -> String {
        let text = field.initial.as_deref().unwrap_or_default().trim();
        match &field.sce_type {
            SceType::Enum(r) => {
                let imported = self.enum_import(&r.alias);
                crate::forge::enum_naming::variant_ref(
                    self.lang,
                    &imported.qualified,
                    &imported.source_name,
                    text,
                )
            }
            SceType::Bool => {
                let value = text == "true";
                match (self.lang, value) {
                    (crate::language::Language::Python, true) => "True".into(),
                    (crate::language::Language::Python, false) => "False".into(),
                    (
                        crate::language::Language::Rust
                        | crate::language::Language::Cpp
                        | crate::language::Language::Kotlin
                        | crate::language::Language::Go
                        | crate::language::Language::C11,
                        true,
                    ) => "true".into(),
                    (
                        crate::language::Language::Rust
                        | crate::language::Language::Cpp
                        | crate::language::Language::Kotlin
                        | crate::language::Language::Go
                        | crate::language::Language::C11,
                        false,
                    ) => "false".into(),
                    (crate::language::Language::Swift, true) => "true".into(),
                    (crate::language::Language::Swift, false) => "false".into(),
                }
            }
            ty if ty.is_numeric() => {
                let source = ty
                    .numeric_literal(text)
                    .map(|n| n.to_source())
                    .unwrap_or_else(|_| text.to_string());
                self.literal(&source, ty)
            }
            other => unreachable!(
                "initial_expr for a {other:?} cell — a string's text is written by \
                 its template, and a bytes cell is refused before any renderer runs"
            ),
        }
    }

    /// Load a kind template by name (e.g. "transform" → "transform.h.jinja2").
    fn load_template<'a>(
        &self,
        env: &'a minijinja::Environment,
        kind: &str,
    ) -> Result<minijinja::Template<'a, 'a>, ForgeError> {
        let name = format!("{}.{}.jinja2", kind, self.template_ext());
        env.get_template(&name)
            .map_err(|e| GenerateError::TemplateLoad(e.to_string()).into())
    }

    /// Render a template from a serde_json::Map context.
    pub fn render(
        &self,
        env: &minijinja::Environment,
        kind: &str,
        mut ctx: serde_json::Map<String, serde_json::Value>,
    ) -> Result<String, ForgeError> {
        let tmpl = self.load_template(env, kind)?;
        // What this language's files must import, and how to see that they do:
        // the context key a template lists, the reader of the text, and the
        // spelling an import has in the finished file.
        type Reader = fn(&str) -> Vec<&'static str>;
        let (key, read, spelled, unit): (&str, Reader, fn(&str) -> String, &str) = match self.lang {
            crate::language::Language::Go => (
                "std_imports",
                crate::std_imports::go_used_in,
                |package| format!("\"{package}\""),
                "package",
            ),
            crate::language::Language::Cpp => (
                "std_includes",
                crate::std_imports::cpp_used_in,
                |header| format!("#include <{header}>"),
                "header",
            ),
            // C11 reads no standard header off the text (its templates include
            // what they need), but the forge runtime's integer header below.
            crate::language::Language::C11 => (
                "std_includes",
                |_| Vec::new(),
                |header| format!("#include <{header}>"),
                "header",
            ),
            // Swift imports modules, and a module a file does not use costs it
            // nothing: what a renderer imports is decided by its own context
            // (`swift_uses_forge_runtime`).
            crate::language::Language::Rust
            | crate::language::Language::Kotlin
            | crate::language::Language::Python
            | crate::language::Language::Swift => {
                let value = minijinja::Value::from_serialize(&ctx);
                return Ok(tmpl.render(value).map_err(error::render_error)?);
            }
        };
        // Go refuses a file that names a package it does not import and a
        // file that imports one it never names; a C++ file that names
        // `std::string` without `<string>` builds only where another header
        // happens to include it. So the import block is a fact about the TEXT
        // the expression emitters produced (`math.Floor` for `floor`,
        // `strconv.FormatInt` or `std::to_string` for a string joined to an
        // integer), which a template cannot know until the text exists.
        //
        // Decided here, once, for every template of these languages: render
        // with nothing listed, read which units the result uses, and render
        // again with exactly those. A template lists the context key in its
        // import block and states nothing about which function needs which.
        // Reading the text rather than a flag computed upstream is the same
        // reason `transform` always gave: a flag can disagree with what the
        // emitter wrote, and here that is a broken build in both directions.
        //
        // Go has one more import of this kind that is not a standard package:
        // the forge runtime, bound as `scealgorithm`. A body reaches for it
        // for the checked operations of a `may-fail` algorithm AND for a
        // conditional whose value is not a plain number or `bool` (an enum
        // lowers to `scealgorithm.Choose`), and the second reason has nothing
        // to do with `may-fail` — so the template's own flag said "no import"
        // beside a body that named it. It is read off the text the same way,
        // and a template lists `uses_scealgorithm` in its import block.
        //
        // The runtime's `optional` package (docs/adr/0055) is the same kind of
        // import: an algorithm or a payload that holds a value that may be absent
        // names `optional.Of[T]`, and one whose optional values are only read
        // through methods names it nowhere. It is read off the text the same way,
        // and a template lists `uses_optional` in its import block.
        //
        // The runtime's `codec` package is one more: a procedure, a validator
        // or an algorithm that makes or reads the bounded value a codec
        // printed from its plan holds a byte string or a text in names
        // `codec.MakeBytes` or `codec.OptionalBytes` (docs/adr/0081 step 4),
        // and one that reads no such element names it nowhere. A codec's own
        // file always imports it. It is read off the text the same way, and a
        // template lists `uses_forge_codec` in its import block.
        //
        // C++ and C11 have the same kind of import in the forge runtime's
        // integer header (`sce/forge/algorithm.h` in C++, `sce/c/forge/algorithm.h`
        // in C11): a `may-fail` body names its checked operations, and ANY body
        // that wraps or saturates names its wrapping and saturating ones
        // (docs/adr/0063) — the second has nothing
        // to do with `may-fail`, in an algorithm or in a transform. It is read off
        // the text the same way, and a template lists `uses_forge_algorithm`
        // in its include block.
        let go = matches!(self.lang, crate::language::Language::Go);
        let c_family = matches!(
            self.lang,
            crate::language::Language::Cpp | crate::language::Language::C11
        );
        ctx.insert(key.into(), serde_json::Value::Array(Vec::new()));
        if go {
            ctx.insert("uses_scealgorithm".into(), false.into());
            ctx.insert("uses_optional".into(), false.into());
            ctx.insert("uses_forge_codec".into(), false.into());
        }
        if c_family {
            ctx.insert("uses_forge_algorithm".into(), false.into());
        }
        let first = tmpl
            .render(minijinja::Value::from_serialize(&ctx))
            .map_err(error::render_error)?;
        // A unit the template already imports by itself (a C++ template that
        // always includes `<string>`) needs nothing more said.
        let used: Vec<&'static str> = read(&first)
            .into_iter()
            .filter(|unit| !first.contains(&spelled(unit)))
            .collect();
        let runtime = go
            && crate::std_imports::go_uses_forge_runtime(&first)
            && !first.contains(crate::std_imports::GO_FORGE_RUNTIME_PATH);
        let optional = go
            && crate::std_imports::go_uses_optional(&first)
            && !first.contains(crate::std_imports::GO_FORGE_OPTIONAL_PATH);
        let forge_codec = go
            && crate::std_imports::go_uses_codec(&first)
            && !first.contains(crate::std_imports::GO_FORGE_CODEC_PATH);
        let algorithm_header = if matches!(self.lang, crate::language::Language::Cpp) {
            crate::std_imports::FORGE_ALGORITHM_HEADER
        } else {
            crate::std_imports::C11_FORGE_ALGORITHM_HEADER
        };
        let forge_algorithm = c_family
            && !first.contains(algorithm_header)
            && if matches!(self.lang, crate::language::Language::Cpp) {
                crate::std_imports::cpp_uses_forge_algorithm(&first)
            } else {
                crate::std_imports::c_uses_forge_algorithm(&first)
            };
        if used.is_empty() && !runtime && !optional && !forge_codec && !forge_algorithm {
            return Ok(first);
        }
        if forge_codec {
            ctx.insert("uses_forge_codec".into(), true.into());
        }
        if forge_algorithm {
            ctx.insert("uses_forge_algorithm".into(), true.into());
        }
        ctx.insert(
            key.into(),
            serde_json::Value::Array(used.iter().map(|p| (*p).into()).collect()),
        );
        if runtime {
            ctx.insert("uses_scealgorithm".into(), true.into());
        }
        if optional {
            ctx.insert("uses_optional".into(), true.into());
        }
        let second = tmpl
            .render(minijinja::Value::from_serialize(&ctx))
            .map_err(error::render_error)?;
        // A template that does not list the key would produce a file that does
        // not build, and say nothing. Say it here.
        if let Some(missing) = used.iter().find(|unit| !second.contains(&spelled(unit))) {
            return Err(GenerateError::TemplateLoad(format!(
                "the {:?} `{kind}` template emits code that uses the {unit} `{missing}` but \
                 does not list `{key}` in its imports",
                self.lang
            ))
            .into());
        }
        if runtime && !second.contains(crate::std_imports::GO_FORGE_RUNTIME_PATH) {
            return Err(GenerateError::TemplateLoad(format!(
                "the {:?} `{kind}` template emits code that uses `{}` but does not list \
                 `uses_scealgorithm` in its imports",
                self.lang,
                crate::std_imports::GO_FORGE_RUNTIME_ALIAS
            ))
            .into());
        }
        if optional && !second.contains(crate::std_imports::GO_FORGE_OPTIONAL_PATH) {
            return Err(GenerateError::TemplateLoad(format!(
                "the {:?} `{kind}` template emits code that uses `{}` but does not list \
                 `uses_optional` in its imports",
                self.lang,
                crate::std_imports::GO_FORGE_OPTIONAL_NAME
            ))
            .into());
        }
        if forge_codec && !second.contains(crate::std_imports::GO_FORGE_CODEC_PATH) {
            return Err(GenerateError::TemplateLoad(format!(
                "the {:?} `{kind}` template emits code that uses `{}` but does not list \
                 `uses_forge_codec` in its imports",
                self.lang,
                crate::std_imports::GO_FORGE_CODEC_NAME
            ))
            .into());
        }
        if forge_algorithm && !second.contains(algorithm_header) {
            return Err(GenerateError::TemplateLoad(format!(
                "the {:?} `{kind}` template emits code that names the forge runtime's integer \
                 operations but does not list `uses_forge_algorithm` in its includes",
                self.lang
            ))
            .into());
        }
        Ok(second)
    }

    /// Insert standard import fields into a context map.
    pub fn insert_imports(
        &self,
        ctx: &mut serde_json::Map<String, serde_json::Value>,
        imports: &[ImportContext],
    ) {
        let (has_imports, all_imports, stateful_imports) = build_template_imports(imports);
        ctx.insert("has_imports".into(), has_imports.into());
        ctx.insert(
            "imports".into(),
            serde_json::to_value(&stateful_imports).unwrap_or_default(),
        );
        ctx.insert(
            "all_imports".into(),
            serde_json::to_value(&all_imports).unwrap_or_default(),
        );
    }

    // ── Codec-specific helpers ──────────────────────────────────

    /// Template-facing type key for codec fields (e.g. "cpp_type", "kt_type").
    pub fn codec_type_key(&self) -> &'static str {
        match self.lang {
            crate::language::Language::Cpp => "cpp_type",
            crate::language::Language::Kotlin => "kt_type",
            crate::language::Language::Rust => "rs_type",
            crate::language::Language::Go => "go_type",
            crate::language::Language::Python => "py_type",
            crate::language::Language::C11 => "c_type",
            crate::language::Language::Swift => no_swift_emitter("LangCtx::codec_type_key"),
        }
    }

    /// Codec field ID: Go PascalCase, Rust/Python/C11 snake_case, others as-is.
    pub fn codec_field_id(&self, id: &str) -> String {
        match self.lang {
            crate::language::Language::Go => letter_case::to_pascal_case(id.to_string()),
            crate::language::Language::Rust
            | crate::language::Language::Python
            | crate::language::Language::C11 => letter_case::to_snake_case(id.to_string()),
            // A Swift struct names a field as the document does.
            crate::language::Language::Cpp
            | crate::language::Language::Kotlin
            | crate::language::Language::Swift => id.to_string(),
        }
    }

    /// [`Self::codec_field_id`] for the function that DECODES: the name the
    /// value read off the wire is bound to, and read back by a later field.
    /// See [`crate::forge::local_spelling::python_field_local`] for why Python's differs.
    pub fn codec_field_decode_local(&self, id: &str) -> String {
        codec_field_decode_local(id, self.lang)
    }

    /// Self/receiver prefix for codec encode field references.
    pub fn codec_field_ref(&self, name: &str) -> String {
        match self.lang {
            crate::language::Language::Rust | crate::language::Language::Python => {
                format!("self.{name}")
            }
            crate::language::Language::Go => format!("s.{name}"),
            // C11's encode is a free function `encode(const struct_t *self)`
            // so member access goes through the pointer with `->`.
            crate::language::Language::C11 => format!("self->{name}"),
            crate::language::Language::Cpp | crate::language::Language::Kotlin => name.to_string(),
            crate::language::Language::Swift => no_swift_emitter("LangCtx::codec_field_ref"),
        }
    }

    /// Cast expression to byte (uint8) for encode.
    pub fn codec_to_byte(&self, expr: &str) -> String {
        match self.lang {
            crate::language::Language::Cpp => format!("static_cast<uint8_t>({expr})"),
            crate::language::Language::Kotlin => format!("({expr}).toByte()"),
            // Both callers (sub-byte field + sub-byte group compose) build a
            // u8-typed expression that `write_u8` takes directly, so an `as u8`
            // would be a no-op cast (clippy::unnecessary_cast).
            crate::language::Language::Rust => expr.to_string(),
            crate::language::Language::Go => format!("byte({expr})"),
            crate::language::Language::Python => format!("({expr}) & 0xFF"),
            crate::language::Language::C11 => format!("(uint8_t)({expr})"),
            crate::language::Language::Swift => no_swift_emitter("LangCtx::codec_to_byte"),
        }
    }

    /// Validator previous-value variable name per language convention.
    pub fn prev_name(&self, id: &str) -> String {
        match self.lang {
            crate::language::Language::Rust
            | crate::language::Language::Python
            | crate::language::Language::C11 => {
                format!("prev_{}", letter_case::to_snake_case(id.to_string()))
            }
            // A member of the class that the method reads bare, so under the
            // generator's own prefix: an input called `prevSpeed` beside the
            // member for the input `speed` would otherwise be assigned to.
            crate::language::Language::Kotlin => {
                format!("scePrev{}", letter_case::to_pascal_case(id.to_string()))
            }
            crate::language::Language::Cpp | crate::language::Language::Go => {
                format!("prev{}", letter_case::to_pascal_case(self.local_id(id)))
            }
            // A member of the class the method reads bare, under the generator's own
            // prefix, as Kotlin's is.
            crate::language::Language::Swift => {
                format!("scePrev{}", letter_case::to_pascal_case(id.to_string()))
            }
        }
    }
}
