// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A test suite's document closure read into its image (docs/adr/0242, D2 and
//! D3). Every document is read exactly as generation reads it: each is compiled
//! for C++ first, so what `generate` refuses is refused here by the same record,
//! and what is taken into the image is what that run read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::generator::suite_image::{image_configuration, image_suite, image_test_case};
use crate::forge::generator::ImportContext;
use crate::forge::model::{ForgeDocument, ForgeImport, ForgeKind, ParsedForge};
use crate::forge::static_lowering::program::ProgramTarget;
use crate::generator::Language;
use crate::model::SCXMLModel;
use crate::suite_image::program::ImageProgram;
use crate::suite_image::tables::{ImageConfiguration, ImageTestCase};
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
/// instruction set, and read out of the slots the walk wrote.
fn program(path: &Path, model: &SCXMLModel) -> Result<ImageProgram, Refused> {
    let mut written = model.clone();
    let machine = written.name.clone();
    let lowering = crate::forge::static_lowering::lower(&mut written, &machine, &ProgramTarget)
        .map_err(|e| Located::new(ForgeError::from(e), path.display().to_string(), None, None))?;
    ImageProgram::of(&written, &lowering).map_err(|why| refused(path, why))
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
        let mut lowered = None;
        crate::lower_statechart_component(path, self.options, &mut lowered)?;
        let model = lowered.ok_or_else(|| refused(path, "a configuration's component"))?;
        let mut component =
            ImageComponent::of(&model.name, &model).map_err(|e| refused(path, e.to_string()))?;
        component.program = program(path, &model)?;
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

/// The image of the test suite at `suite_path`: its closure read and held to
/// everything generation for C++ holds it to. `include_dirs` are where its
/// fragments resolve, and `provenance` says which generator and which documents
/// the image is of.
///
/// The image holds each component's tables and behaviour program and no matcher
/// trees yet (docs/SCE_SUITE_IMAGE.md), so nothing runs it yet.
pub fn compile_suite_image(
    suite_path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    provenance: Provenance,
) -> Result<SuiteImage, Refused> {
    let mut closure = Closure {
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
    };
    let (parsed, imports) = closure.read(suite_path)?;
    let ForgeDocument::TestSuite(document) = &parsed.document else {
        return Err(refused(suite_path, "a suite image is of a test suite"));
    };
    let mut numbers = BTreeMap::new();
    for import in &parsed.imports {
        if import.kind == ForgeKind::TestCase {
            let number = closure.test_case(&imported(suite_path, import))?;
            numbers.insert(import.alias.clone(), number);
        }
    }
    let suite = image_suite(
        document,
        &imports,
        |alias| numbers.get(alias).copied(),
        &mut closure.types,
    )
    .map_err(|e| Located::in_file(e, suite_path.display().to_string()))?;
    Ok(SuiteImage {
        provenance,
        types: closure.types.into_types(),
        components: closure.components,
        configurations: closure.configurations,
        test_cases: closure.test_cases,
        suite: Some(suite),
    })
}
