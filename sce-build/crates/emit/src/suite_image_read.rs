// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A test suite's document closure read into its image (docs/adr/0242, D2 and
//! D3). Every document is read exactly as generation reads it: each is compiled
//! for C++ first, so what `generate` refuses is refused here by the same record,
//! and what is taken into the image is what that run read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::generator::suite_image::{
    image_configuration, image_suite, image_template, image_test_case,
};
use crate::forge::generator::ImportContext;
use crate::forge::import_context::import_type_scope;
use crate::forge::model::{ForgeDocument, ForgeImport, ForgeKind, ParsedForge};
use crate::forge::static_lowering::program::ProgramTarget;
use crate::generator::Language;
use crate::model::SCXMLModel;
use crate::suite_image::program::ImageProgram;
use crate::suite_image::tables::{ImageConfiguration, ImageSuiteTable, ImageTestCase};
use crate::suite_image::template::ImageTemplate;
use crate::suite_image::types::TypeTable;
use crate::suite_image::{ImageComponent, Provenance, SuiteImage};
use crate::ForgeCompileOptions;

type Refused = Located<ForgeError>;

/// The read of one suite's closure: every component, configuration and test
/// case once, by the file that holds it.
struct Closure<'a> {
    include_dirs: &'a [PathBuf],
    options: &'a ForgeCompileOptions,
    types: TypeTable,
    components: Vec<ImageComponent>,
    component_files: BTreeMap<PathBuf, u32>,
    component_names: BTreeMap<String, u32>,
    configurations: Vec<ImageConfiguration>,
    configuration_files: BTreeMap<PathBuf, u32>,
    test_cases: Vec<ImageTestCase>,
    test_case_files: BTreeMap<PathBuf, u32>,
    templates: Vec<ImageTemplate>,
    /// Each template's file, by the name its unit has.
    template_files: BTreeMap<String, PathBuf>,
}

/// A refusal of `path` for `why`.
fn refused(path: &Path, why: impl Into<String>) -> Refused {
    Located::new(
        ForgeError::from(GenerateError::unsupported(why.into())),
        path.display().to_string(),
        None,
        None,
    )
}

/// The behaviour of `model`, a test component as the lowering of §12.3 leaves it:
/// lowered once more, its expressions and statements as forms of the
/// instruction set, and read out of the slots the walk wrote. The types of its
/// module parameters are interned in `types`.
fn program(
    path: &Path,
    options: &ForgeCompileOptions,
    model: &SCXMLModel,
    types: &mut TypeTable,
) -> Result<ImageProgram, Refused> {
    let mut written = model.clone();
    let machine = written.name.clone();
    let lowering = crate::forge::static_lowering::lower(&mut written, &machine, &ProgramTarget)
        .map_err(|e| Located::new(ForgeError::from(e), path.display().to_string(), None, None))?;
    let scope = import_type_scope(&component_imports(path, options, model)?);
    ImageProgram::of(&written, &lowering, &mut |id| {
        let declared = model
            .variables
            .iter()
            .find(|variable| variable.id == id)
            .and_then(|variable| variable.value_type.clone())
            .ok_or_else(|| format!("the module parameter '{id}' declares no type"))?
            .bounded()
            .map_err(|_| {
                format!("the module parameter '{id}' of a type whose bound is not stated")
            })?;
        types.intern(&declared, &scope).map_err(|e| e.to_string())
    })
    .map_err(|why| refused(path, why))
}

/// The imports of the component at `path` as generation for C++ resolves them.
fn component_imports(
    path: &Path,
    options: &ForgeCompileOptions,
    model: &SCXMLModel,
) -> Result<Vec<ImportContext>, Refused> {
    let label = path.to_string_lossy();
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut imports =
        crate::forge::generator::resolve_imports(&model.forge_imports, &Language::Cpp, options)
            .map_err(|e| Located::in_file(e, label.as_ref()))?;
    crate::validate_and_enrich_imports(
        &mut imports,
        &model.forge_imports,
        base_dir,
        &Language::Cpp,
        options,
        &label,
    )?;
    Ok(imports)
}

/// The rows and program of the test component at `path` as a suite image holds
/// them: what generation for C++ lowers, and no templates (they are the
/// suite's). A construct the image has no form for is refused by name.
pub fn compile_image_component(
    path: &Path,
    options: &ForgeCompileOptions,
) -> Result<ImageComponent, Refused> {
    read_component(path, options, &mut TypeTable::default()).map(|(component, _)| component)
}

/// The image form of the component at `path` and the model it was read from,
/// whose imports name the templates it uses.
fn read_component(
    path: &Path,
    options: &ForgeCompileOptions,
    types: &mut TypeTable,
) -> Result<(ImageComponent, SCXMLModel), Refused> {
    let mut lowered = None;
    crate::lower_statechart_component(path, options, &mut lowered)?;
    let model = lowered.ok_or_else(|| refused(path, "a configuration's component"))?;
    let mut component =
        ImageComponent::of(&model.name, &model).map_err(|e| refused(path, e.to_string()))?;
    component.program = program(path, options, &model, types)?;
    Ok((component, model))
}

/// The document an import of the document at `path` names, as one file.
fn imported(path: &Path, import: &ForgeImport) -> PathBuf {
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let joined = base.join(&import.src);
    crate::confine::canonicalize(&joined).unwrap_or(joined)
}

impl Closure<'_> {
    fn number(count: usize, path: &Path) -> Result<u32, Refused> {
        u32::try_from(count).map_err(|_| refused(path, "a suite image numbers no more documents"))
    }

    /// The forge document at `path` with its imports resolved as generation for
    /// C++ resolves them, after generation has accepted it.
    fn read(&self, path: &Path) -> Result<(ParsedForge, Vec<ImportContext>), Refused> {
        crate::compile_forge_file(path, Language::Cpp, self.include_dirs, self.options)?;
        let loaded = crate::load_forge_source(path, self.include_dirs)?;
        let path_text = path.to_string_lossy();
        let label = crate::DocumentLabel::for_input_path(&path_text);
        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let parsed = crate::forge::parser::parse_forge_with_imports(loaded.text(), label)
            .map_err(|e| loaded.positions.authored(e))?
            .ok_or_else(|| refused(path, "a suite image reads a document of a test"))?;
        let imports = crate::resolved_imports(
            &parsed,
            base_dir,
            Language::Cpp,
            self.options,
            label.diagnostic_label,
        )
        .map_err(|e| loaded.positions.authored(e))?;
        Ok((parsed, imports))
    }

    fn component(&mut self, path: &Path) -> Result<u32, Refused> {
        if let Some(&number) = self.component_files.get(path) {
            return Ok(number);
        }
        let (component, model) = read_component(path, self.options, &mut self.types)?;
        for import in &model.forge_imports {
            if import.kind == ForgeKind::TestTemplate {
                self.template(&imported(path, import))?;
            }
        }
        let number = Self::number(self.components.len(), path)?;
        if self
            .component_names
            .insert(component.name.clone(), number)
            .is_some()
        {
            return Err(refused(
                path,
                format!(
                    "two components of the suite are named '{}', which their generated units \
                     could not both be",
                    component.name
                ),
            ));
        }
        self.components.push(component);
        self.component_files.insert(path.to_path_buf(), number);
        Ok(number)
    }

    /// The template at `path`, and those it references first, each once.
    fn template(&mut self, path: &Path) -> Result<String, Refused> {
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| refused(path, "a template document has no name"))?
            .to_string();
        if let Some(held) = self.template_files.get(&name) {
            return if held == path {
                Ok(name)
            } else {
                Err(refused(
                    path,
                    format!(
                        "two templates of the suite are named '{name}', which their generated \
                         units could not both be"
                    ),
                ))
            };
        }
        self.template_files.insert(name.clone(), path.to_path_buf());
        let (parsed, imports) = self.read(path)?;
        let ForgeDocument::TestTemplate(document) = &parsed.document else {
            return Err(refused(path, "an imported test template"));
        };
        let mut units = BTreeMap::new();
        for import in &parsed.imports {
            if import.kind == ForgeKind::TestTemplate {
                let unit = self.template(&imported(path, import))?;
                units.insert(import.alias.clone(), unit);
            }
        }
        let table = image_template(
            document,
            &name,
            &imports,
            &|alias| units.get(alias).cloned(),
            &mut self.types,
        )
        .map_err(|e| Located::in_file(e, path.display().to_string()))?;
        self.templates.push(table);
        Ok(name)
    }

    fn configuration(&mut self, path: &Path) -> Result<u32, Refused> {
        if let Some(&number) = self.configuration_files.get(path) {
            return Ok(number);
        }
        let (parsed, imports) = self.read(path)?;
        let ForgeDocument::TestConfiguration(document) = &parsed.document else {
            return Err(refused(path, "a test case's configuration"));
        };
        for import in &parsed.imports {
            if import.kind == ForgeKind::TestComponent {
                self.component(&imported(path, import))?;
            }
        }
        let table = image_configuration(document, &imports, &self.component_names, &mut self.types)
            .map_err(|e| Located::in_file(e, path.display().to_string()))?;
        let number = Self::number(self.configurations.len(), path)?;
        self.configurations.push(table);
        self.configuration_files.insert(path.to_path_buf(), number);
        Ok(number)
    }

    fn test_case(&mut self, path: &Path) -> Result<u32, Refused> {
        if let Some(&number) = self.test_case_files.get(path) {
            return Ok(number);
        }
        let (parsed, imports) = self.read(path)?;
        let ForgeDocument::TestCase(document) = &parsed.document else {
            return Err(refused(path, "a suite's test case"));
        };
        let mut numbers = BTreeMap::new();
        for import in &parsed.imports {
            if import.kind == ForgeKind::TestConfiguration {
                let number = self.configuration(&imported(path, import))?;
                numbers.insert(import.alias.clone(), number);
            }
        }
        let table = image_test_case(document, &imports, |alias| numbers.get(alias).copied())
            .map_err(|e| Located::in_file(e, path.display().to_string()))?;
        let number = Self::number(self.test_cases.len(), path)?;
        self.test_cases.push(table);
        self.test_case_files.insert(path.to_path_buf(), number);
        Ok(number)
    }
}

impl<'a> Closure<'a> {
    fn new(include_dirs: &'a [PathBuf], options: &'a ForgeCompileOptions) -> Self {
        Closure {
            include_dirs,
            options,
            types: TypeTable::default(),
            components: Vec::new(),
            component_files: BTreeMap::new(),
            component_names: BTreeMap::new(),
            configurations: Vec::new(),
            configuration_files: BTreeMap::new(),
            test_cases: Vec::new(),
            test_case_files: BTreeMap::new(),
            templates: Vec::new(),
            template_files: BTreeMap::new(),
        }
    }

    /// The tables of the test suite `document` at `path`, whose imports are
    /// `imports`, after its test cases are read.
    fn suite(
        &mut self,
        path: &Path,
        parsed: &ParsedForge,
        imports: &[ImportContext],
    ) -> Result<ImageSuiteTable, Refused> {
        let ForgeDocument::TestSuite(document) = &parsed.document else {
            return Err(refused(path, "a suite image is of a test suite"));
        };
        let mut numbers = BTreeMap::new();
        for import in &parsed.imports {
            if import.kind == ForgeKind::TestCase {
                let number = self.test_case(&imported(path, import))?;
                numbers.insert(import.alias.clone(), number);
            }
        }
        image_suite(
            document,
            imports,
            |alias| numbers.get(alias).copied(),
            &mut self.types,
        )
        .map_err(|e| Located::in_file(e, path.display().to_string()))
    }

    /// What was read, as the image of `suite`, or of the documents alone.
    fn image(self, provenance: Provenance, suite: Option<ImageSuiteTable>) -> SuiteImage {
        SuiteImage {
            provenance,
            types: self.types.into_types(),
            components: self.components,
            configurations: self.configurations,
            test_cases: self.test_cases,
            suite,
            templates: self.templates,
        }
    }
}

/// The image of the test suite at `suite_path`: its closure read and held to
/// everything generation for C++ holds it to. `include_dirs` are where its
/// fragments resolve, and `provenance` says which generator and which documents
/// the image is of.
///
/// The image holds no codec program yet (docs/SCE_SUITE_IMAGE.md), and nothing
/// runs it yet.
pub fn compile_suite_image(
    suite_path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    provenance: Provenance,
) -> Result<SuiteImage, Refused> {
    let mut closure = Closure::new(include_dirs, options);
    let (parsed, imports) = closure.read(suite_path)?;
    let suite = closure.suite(suite_path, &parsed, &imports)?;
    Ok(closure.image(provenance, Some(suite)))
}

/// The image of the document at `path`, a `test-component`, `test-template`,
/// `test-configuration`, `test-case` or `test-suite`, and of what it reaches
/// alone: the document's own tables, those of what it imports that a run of it
/// asks, and the types they name. Only a suite's image holds a suite. Each
/// document is read and held as [`compile_suite_image`] holds it; a document of
/// another kind is refused by name.
pub fn compile_document_image(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    provenance: Provenance,
) -> Result<SuiteImage, Refused> {
    let mut closure = Closure::new(include_dirs, options);
    let loaded = crate::load_forge_source(path, include_dirs)?;
    let path_text = path.to_string_lossy();
    let label = crate::DocumentLabel::for_input_path(&path_text);
    let kind = crate::forge::parser::parse_forge_with_imports(loaded.text(), label)
        .map_err(|e| loaded.positions.authored(e))?
        .map(|parsed| parsed.document.kind());
    let suite = match kind {
        // A `test-component` is a statechart, which the statechart parser reads.
        None => {
            closure.component(path)?;
            None
        }
        Some(ForgeKind::TestTemplate) => {
            closure.template(path)?;
            None
        }
        Some(ForgeKind::TestConfiguration) => {
            closure.configuration(path)?;
            None
        }
        Some(ForgeKind::TestCase) => {
            closure.test_case(path)?;
            None
        }
        Some(ForgeKind::TestSuite) => {
            let (parsed, imports) = closure.read(path)?;
            Some(closure.suite(path, &parsed, &imports)?)
        }
        Some(other) => {
            return Err(refused(
                path,
                format!("a document of the kind {other} has no image"),
            ))
        }
    };
    Ok(closure.image(provenance, suite))
}
