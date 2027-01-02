// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bytes of a suite image (docs/SCE_SUITE_IMAGE.md): the writer and the
//! reader of the layout, and what a reader holds the numbers to.

mod program;

use std::collections::BTreeMap;

use crate::microstep_bounds::MicrostepBounds;

use super::program::VariableStart;
use super::tables::{
    ImageComponentType, ImageConfiguration, ImageEndpoint, ImageExecute, ImageFeature, ImageGiven,
    ImageMapParameter, ImageMessage, ImageModuleParameter, ImageSelection, ImageSuiteTable,
    ImageSystemPort, ImageTestCase,
};
use super::types::{ImageValue, IntType, TypeDescriptor, UnionCase};
use super::{
    malformed, ImageComponent, ImageError, ImageHistory, ImageInvocation, ImageState,
    ImageTransition, ImageTriggers, Provenance, SuiteImage, MAGIC, SUITE_IMAGE_VERSION,
};

const SECTION_COUNT: usize = 8;
/// The kinds of the sections, in the order they stand in.
const SECTIONS: [u32; SECTION_COUNT] = [1, 2, 3, 4, 5, 6, 7, 8];
const HEADER: usize = MAGIC.len() + 2 + 2 + 4 + SECTION_COUNT * 12;
/// The deepest selection a reader follows.
const MAX_SELECTION_DEPTH: usize = 64;

/// One section being written, over the string table all sections share.
#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    strings: Vec<String>,
    index: BTreeMap<String, u32>,
}

impl Writer {
    /// The section written so far, leaving the string table for the next.
    fn section(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    fn u8(&mut self, value: u8) {
        self.out.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn i64(&mut self, value: i64) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn i128(&mut self, value: i128) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn flag(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    fn count(&mut self, count: usize) -> Result<(), ImageError> {
        self.u32(u32::try_from(count).map_err(|_| ImageError::TooLarge("a list"))?);
        Ok(())
    }

    fn string(&mut self, text: &str) -> Result<(), ImageError> {
        let number = match self.index.get(text) {
            Some(&number) => number,
            None => {
                let number = u32::try_from(self.strings.len())
                    .map_err(|_| ImageError::TooLarge("the strings"))?;
                self.strings.push(text.to_string());
                self.index.insert(text.to_string(), number);
                number
            }
        };
        self.u32(number);
        Ok(())
    }

    fn list<T>(
        &mut self,
        items: &[T],
        mut each: impl FnMut(&mut Self, &T) -> Result<(), ImageError>,
    ) -> Result<(), ImageError> {
        self.count(items.len())?;
        for item in items {
            each(self, item)?;
        }
        Ok(())
    }

    fn option<T>(
        &mut self,
        value: Option<&T>,
        each: impl FnOnce(&mut Self, &T) -> Result<(), ImageError>,
    ) -> Result<(), ImageError> {
        match value {
            None => {
                self.u8(0);
                Ok(())
            }
            Some(value) => {
                self.u8(1);
                each(self, value)
            }
        }
    }

    fn words(&mut self, words: &[u16]) -> Result<(), ImageError> {
        self.list(words, |w, &word| {
            w.u16(word);
            Ok(())
        })
    }

    fn strings_list(&mut self, items: &[String]) -> Result<(), ImageError> {
        self.list(items, |w, item| w.string(item))
    }

    fn int_type(&mut self, int: IntType) {
        self.u8(int.bits);
        self.flag(int.signed);
    }

    fn descriptor(&mut self, descriptor: &TypeDescriptor) -> Result<(), ImageError> {
        match descriptor {
            TypeDescriptor::Bool => self.u8(0),
            TypeDescriptor::Int(int) => {
                self.u8(1);
                self.int_type(*int);
            }
            TypeDescriptor::Float { bits } => {
                self.u8(2);
                self.u8(*bits);
            }
            TypeDescriptor::Text { max } => {
                self.u8(3);
                self.u32(*max);
            }
            TypeDescriptor::Bytes { max } => {
                self.u8(4);
                self.u32(*max);
            }
            TypeDescriptor::Enum {
                name,
                underlying,
                strict,
                variants,
            } => {
                self.u8(5);
                self.string(name)?;
                self.int_type(*underlying);
                self.flag(*strict);
                self.list(variants, |w, (name, value)| {
                    w.string(name)?;
                    w.i128(*value);
                    Ok(())
                })?;
            }
            TypeDescriptor::Record { name, fields } => {
                self.u8(6);
                self.string(name)?;
                self.list(fields, |w, (name, ty)| {
                    w.string(name)?;
                    w.u32(*ty);
                    Ok(())
                })?;
            }
            TypeDescriptor::Union {
                name,
                tag,
                tag_enum,
                cases,
            } => {
                self.u8(7);
                self.string(name)?;
                self.string(tag)?;
                self.u32(*tag_enum);
                self.list(cases, |w, case| {
                    w.string(&case.variant)?;
                    w.i128(case.value);
                    w.option(case.record.as_ref(), |w, &record| {
                        w.u32(record);
                        Ok(())
                    })
                })?;
            }
            TypeDescriptor::Optional { elem } => {
                self.u8(8);
                self.u32(*elem);
            }
            TypeDescriptor::List { elem, max } => {
                self.u8(9);
                self.u32(*elem);
                self.u32(*max);
            }
        }
        Ok(())
    }

    fn value(&mut self, value: &ImageValue) -> Result<(), ImageError> {
        match value {
            ImageValue::Bool(value) => {
                self.u8(0);
                self.flag(*value);
            }
            ImageValue::Integer(value) => {
                self.u8(1);
                self.i128(*value);
            }
            ImageValue::Text(text) => {
                self.u8(2);
                self.string(text)?;
            }
            ImageValue::Bytes(bytes) => {
                self.u8(3);
                self.count(bytes.len())?;
                self.out.extend_from_slice(bytes);
            }
            ImageValue::Variant(name) => {
                self.u8(4);
                self.string(name)?;
            }
        }
        Ok(())
    }

    fn selection(&mut self, selection: &ImageSelection, depth: usize) -> Result<(), ImageError> {
        if depth > MAX_SELECTION_DEPTH {
            return Err(ImageError::TooLarge("the depth of a selection"));
        }
        match selection {
            ImageSelection::Feature(number) => {
                self.u8(0);
                self.u32(*number);
                Ok(())
            }
            ImageSelection::All(parts) => {
                self.u8(1);
                self.list(parts, |w, part| w.selection(part, depth + 1))
            }
            ImageSelection::Any(parts) => {
                self.u8(2);
                self.list(parts, |w, part| w.selection(part, depth + 1))
            }
        }
    }

    fn component(&mut self, component: &ImageComponent) -> Result<(), ImageError> {
        self.string(&component.name)?;
        self.strings_list(&component.events)?;
        self.list(&component.states, |w, state| {
            w.string(&state.name)?;
            w.u16(state.parent);
            w.u16(state.last_descendant);
            w.u16(state.kind_initial);
            Ok(())
        })?;
        self.list(&component.histories, |w, history| {
            w.string(&history.name)?;
            w.u16(history.deep_parent);
            w.u16(history.default_transition);
            Ok(())
        })?;
        self.list(&component.transitions, |w, transition| {
            w.u16(transition.flags_source);
            w.u16(transition.targets);
            Ok(())
        })?;
        self.words(&component.pool)?;
        self.u16(component.initial);
        let bounds = &component.bounds;
        for bound in [
            bounds.configuration,
            bounds.enabled,
            bounds.history_defaults,
            bounds.depth,
            bounds.entry_walk,
        ] {
            self.count(bound)?;
        }
        self.u32(component.ceiling);
        self.list(&component.invocations, |w, invocation| {
            w.u16(invocation.state);
            w.string(&invocation.ptc)
        })?;
        self.words(&component.selection.first_written)?;
        self.words(&component.selection.triggers)?;
        self.words(&component.selection.trigger_events)?;
        self.program(&component.program)
    }

    fn endpoint(&mut self, endpoint: &ImageEndpoint) -> Result<(), ImageError> {
        self.string(&endpoint.component)?;
        self.string(&endpoint.port)
    }

    fn messages(&mut self, messages: &[ImageMessage]) -> Result<(), ImageError> {
        self.list(messages, |w, message| {
            w.string(&message.name)?;
            w.string(&message.event)?;
            w.u32(message.record);
            Ok(())
        })
    }

    fn configuration(&mut self, configuration: &ImageConfiguration) -> Result<(), ImageError> {
        self.string(&configuration.name)?;
        self.u32(configuration.mtc);
        self.list(&configuration.ptcs, |w, (id, ty)| {
            w.string(id)?;
            w.u32(*ty);
            Ok(())
        })?;
        self.list(&configuration.component_types, |w, ty| {
            w.u32(ty.component);
            w.strings_list(&ty.ports)?;
            w.list(&ty.capacities, |w, (port, capacity)| {
                w.string(port)?;
                w.u32(*capacity);
                Ok(())
            })?;
            w.strings_list(&ty.timers)
        })?;
        self.list(&configuration.connections, |w, (a, b)| {
            w.endpoint(a)?;
            w.endpoint(b)
        })?;
        self.list(&configuration.mappings, |w, (port, system_port)| {
            w.endpoint(port)?;
            w.string(system_port)
        })?;
        self.strings_list(&configuration.module_parameters)?;
        self.list(&configuration.system_ports, |w, port| {
            w.string(&port.id)?;
            w.messages(&port.inputs)?;
            w.messages(&port.outputs)?;
            for bound in [port.octets_in, port.octets_out] {
                w.option(bound.as_ref(), |w, &bound| {
                    w.u32(bound);
                    Ok(())
                })?;
            }
            w.list(&port.parameters, |w, parameter| {
                w.string(&parameter.name)?;
                w.u32(parameter.ty);
                match &parameter.given {
                    ImageGiven::ModuleParameter(id) => {
                        w.u8(0);
                        w.string(id)
                    }
                    ImageGiven::Value(value) => {
                        w.u8(1);
                        w.value(value)
                    }
                }
            })
        })
    }

    fn test_case(&mut self, case: &ImageTestCase) -> Result<(), ImageError> {
        self.string(&case.name)?;
        self.option(case.description.as_ref(), |w, text| w.string(text))?;
        self.u32(case.configuration);
        Ok(())
    }

    fn suite(&mut self, suite: &ImageSuiteTable) -> Result<(), ImageError> {
        self.string(&suite.name)?;
        self.option(suite.version.as_ref(), |w, text| w.string(text))?;
        self.list(&suite.parameters, |w, parameter| {
            w.string(&parameter.id)?;
            w.u32(parameter.ty);
            w.option(parameter.default.as_ref(), |w, value| w.value(value))?;
            w.option(parameter.description.as_ref(), |w, text| w.string(text))?;
            w.flag(parameter.secret);
            Ok(())
        })?;
        self.list(&suite.features, |w, feature| {
            w.string(&feature.name)?;
            w.strings_list(&feature.requires)
        })?;
        self.list(&suite.executes, |w, execute| {
            w.u32(execute.test_case);
            w.option(execute.guard.as_ref(), |w, &guard| {
                w.i64(guard);
                Ok(())
            })?;
            w.option(execute.max_rounds.as_ref(), |w, &rounds| {
                w.u32(rounds);
                Ok(())
            })?;
            w.option(execute.selection.as_ref(), |w, selection| {
                w.selection(selection, 0)
            })
        })
    }
}

/// A reader of one section.
struct Reader<'a> {
    rest: &'a [u8],
    strings: &'a [String],
}

impl<'a> Reader<'a> {
    fn new(rest: &'a [u8], strings: &'a [String]) -> Self {
        Self { rest, strings }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], ImageError> {
        if length > self.rest.len() {
            return Err(malformed("it ends early"));
        }
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ImageError> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    fn u8(&mut self) -> Result<u8, ImageError> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, ImageError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, ImageError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn i64(&mut self) -> Result<i64, ImageError> {
        Ok(i64::from_le_bytes(self.array()?))
    }

    fn i128(&mut self) -> Result<i128, ImageError> {
        Ok(i128::from_le_bytes(self.array()?))
    }

    fn flag(&mut self) -> Result<bool, ImageError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(malformed("a flag that is neither 0 nor 1")),
        }
    }

    fn string(&mut self) -> Result<String, ImageError> {
        let number = self.u32()? as usize;
        self.strings
            .get(number)
            .cloned()
            .ok_or_else(|| malformed("a string the table does not hold"))
    }

    fn list<T>(
        &mut self,
        mut each: impl FnMut(&mut Self) -> Result<T, ImageError>,
    ) -> Result<Vec<T>, ImageError> {
        let count = self.u32()?;
        let mut items = Vec::new();
        for _ in 0..count {
            items.push(each(self)?);
        }
        Ok(items)
    }

    fn option<T>(
        &mut self,
        each: impl FnOnce(&mut Self) -> Result<T, ImageError>,
    ) -> Result<Option<T>, ImageError> {
        if self.flag()? {
            each(self).map(Some)
        } else {
            Ok(None)
        }
    }

    fn words(&mut self) -> Result<Vec<u16>, ImageError> {
        self.list(Self::u16)
    }

    fn strings_list(&mut self) -> Result<Vec<String>, ImageError> {
        self.list(Self::string)
    }

    fn int_type(&mut self) -> Result<IntType, ImageError> {
        let bits = self.u8()?;
        if !matches!(bits, 8 | 16 | 32 | 64) {
            return Err(malformed("an integer of no width"));
        }
        Ok(IntType {
            bits,
            signed: self.flag()?,
        })
    }

    fn descriptor(&mut self) -> Result<TypeDescriptor, ImageError> {
        Ok(match self.u8()? {
            0 => TypeDescriptor::Bool,
            1 => TypeDescriptor::Int(self.int_type()?),
            2 => {
                let bits = self.u8()?;
                if !matches!(bits, 32 | 64) {
                    return Err(malformed("a float of no width"));
                }
                TypeDescriptor::Float { bits }
            }
            3 => TypeDescriptor::Text { max: self.u32()? },
            4 => TypeDescriptor::Bytes { max: self.u32()? },
            5 => TypeDescriptor::Enum {
                name: self.string()?,
                underlying: self.int_type()?,
                strict: self.flag()?,
                variants: self.list(|r| Ok((r.string()?, r.i128()?)))?,
            },
            6 => TypeDescriptor::Record {
                name: self.string()?,
                fields: self.list(|r| Ok((r.string()?, r.u32()?)))?,
            },
            7 => TypeDescriptor::Union {
                name: self.string()?,
                tag: self.string()?,
                tag_enum: self.u32()?,
                cases: self.list(|r| {
                    Ok(UnionCase {
                        variant: r.string()?,
                        value: r.i128()?,
                        record: r.option(Self::u32)?,
                    })
                })?,
            },
            8 => TypeDescriptor::Optional { elem: self.u32()? },
            9 => TypeDescriptor::List {
                elem: self.u32()?,
                max: self.u32()?,
            },
            _ => return Err(malformed("a type of no known kind")),
        })
    }

    fn value(&mut self) -> Result<ImageValue, ImageError> {
        Ok(match self.u8()? {
            0 => ImageValue::Bool(self.flag()?),
            1 => ImageValue::Integer(self.i128()?),
            2 => ImageValue::Text(self.string()?),
            3 => {
                let length = self.u32()? as usize;
                ImageValue::Bytes(self.take(length)?.to_vec())
            }
            4 => ImageValue::Variant(self.string()?),
            _ => return Err(malformed("a value of no known kind")),
        })
    }

    fn selection(&mut self, depth: usize) -> Result<ImageSelection, ImageError> {
        if depth > MAX_SELECTION_DEPTH {
            return Err(malformed("a selection too deep"));
        }
        Ok(match self.u8()? {
            0 => ImageSelection::Feature(self.u32()?),
            1 => ImageSelection::All(self.list(|r| r.selection(depth + 1))?),
            2 => ImageSelection::Any(self.list(|r| r.selection(depth + 1))?),
            _ => return Err(malformed("a selection of no known kind")),
        })
    }

    fn component(&mut self) -> Result<ImageComponent, ImageError> {
        let component = ImageComponent {
            name: self.string()?,
            events: self.strings_list()?,
            states: self.list(|r| {
                Ok(ImageState {
                    name: r.string()?,
                    parent: r.u16()?,
                    last_descendant: r.u16()?,
                    kind_initial: r.u16()?,
                })
            })?,
            histories: self.list(|r| {
                Ok(ImageHistory {
                    name: r.string()?,
                    deep_parent: r.u16()?,
                    default_transition: r.u16()?,
                })
            })?,
            transitions: self.list(|r| {
                Ok(ImageTransition {
                    flags_source: r.u16()?,
                    targets: r.u16()?,
                })
            })?,
            pool: self.words()?,
            initial: self.u16()?,
            bounds: MicrostepBounds {
                configuration: self.u32()? as usize,
                enabled: self.u32()? as usize,
                history_defaults: self.u32()? as usize,
                depth: self.u32()? as usize,
                entry_walk: self.u32()? as usize,
            },
            ceiling: self.u32()?,
            invocations: self.list(|r| {
                Ok(ImageInvocation {
                    state: r.u16()?,
                    ptc: r.string()?,
                })
            })?,
            selection: ImageTriggers {
                first_written: self.words()?,
                triggers: self.words()?,
                trigger_events: self.words()?,
            },
            program: self.program()?,
        };
        component.check()?;
        Ok(component)
    }

    fn endpoint(&mut self) -> Result<ImageEndpoint, ImageError> {
        Ok(ImageEndpoint {
            component: self.string()?,
            port: self.string()?,
        })
    }

    fn messages(&mut self) -> Result<Vec<ImageMessage>, ImageError> {
        self.list(|r| {
            Ok(ImageMessage {
                name: r.string()?,
                event: r.string()?,
                record: r.u32()?,
            })
        })
    }

    fn configuration(&mut self) -> Result<ImageConfiguration, ImageError> {
        Ok(ImageConfiguration {
            name: self.string()?,
            mtc: self.u32()?,
            ptcs: self.list(|r| Ok((r.string()?, r.u32()?)))?,
            component_types: self.list(|r| {
                Ok(ImageComponentType {
                    component: r.u32()?,
                    ports: r.strings_list()?,
                    capacities: r.list(|r| Ok((r.string()?, r.u32()?)))?,
                    timers: r.strings_list()?,
                })
            })?,
            connections: self.list(|r| Ok((r.endpoint()?, r.endpoint()?)))?,
            mappings: self.list(|r| Ok((r.endpoint()?, r.string()?)))?,
            module_parameters: self.strings_list()?,
            system_ports: self.list(|r| {
                Ok(ImageSystemPort {
                    id: r.string()?,
                    inputs: r.messages()?,
                    outputs: r.messages()?,
                    octets_in: r.option(Self::u32)?,
                    octets_out: r.option(Self::u32)?,
                    parameters: r.list(|r| {
                        let name = r.string()?;
                        let ty = r.u32()?;
                        let given = match r.u8()? {
                            0 => ImageGiven::ModuleParameter(r.string()?),
                            1 => ImageGiven::Value(r.value()?),
                            _ => return Err(malformed("a map parameter of no known kind")),
                        };
                        Ok(ImageMapParameter { name, ty, given })
                    })?,
                })
            })?,
        })
    }

    fn test_case(&mut self) -> Result<ImageTestCase, ImageError> {
        Ok(ImageTestCase {
            name: self.string()?,
            description: self.option(Self::string)?,
            configuration: self.u32()?,
        })
    }

    fn suite(&mut self) -> Result<ImageSuiteTable, ImageError> {
        Ok(ImageSuiteTable {
            name: self.string()?,
            version: self.option(Self::string)?,
            parameters: self.list(|r| {
                Ok(ImageModuleParameter {
                    id: r.string()?,
                    ty: r.u32()?,
                    default: r.option(Self::value)?,
                    description: r.option(Self::string)?,
                    secret: r.flag()?,
                })
            })?,
            features: self.list(|r| {
                Ok(ImageFeature {
                    name: r.string()?,
                    requires: r.strings_list()?,
                })
            })?,
            executes: self.list(|r| {
                Ok(ImageExecute {
                    test_case: r.u32()?,
                    guard: r.option(Self::i64)?,
                    max_rounds: r.option(Self::u32)?,
                    selection: r.option(|r| r.selection(0))?,
                })
            })?,
        })
    }

    fn end(&self) -> Result<(), ImageError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(malformed("a section holds bytes nothing reads"))
        }
    }
}

impl SuiteImage {
    /// The image's bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, ImageError> {
        let mut writer = Writer::default();
        writer.string(&self.provenance.generator)?;
        writer.string(&self.provenance.documents)?;
        let provenance = writer.section();
        writer.list(&self.types, |w, ty| w.descriptor(ty))?;
        let types = writer.section();
        writer.list(&self.components, |w, component| w.component(component))?;
        let components = writer.section();
        writer.list(&self.configurations, |w, configuration| {
            w.configuration(configuration)
        })?;
        let configurations = writer.section();
        writer.list(&self.test_cases, |w, case| w.test_case(case))?;
        let test_cases = writer.section();
        writer.option(self.suite.as_ref(), |w, suite| w.suite(suite))?;
        let suite = writer.section();
        writer.list(&self.templates, |w, template| w.template_table(template))?;
        let templates = writer.section();

        // The string table is written last, once every section has put its
        // strings in it, and stands first.
        let strings = std::mem::take(&mut writer.strings);
        writer.list(&strings, |w, text| {
            w.count(text.len())?;
            w.out.extend_from_slice(text.as_bytes());
            Ok(())
        })?;
        let table = writer.section();

        let bodies = [
            table,
            provenance,
            types,
            components,
            configurations,
            test_cases,
            suite,
            templates,
        ];
        let mut head = Writer::default();
        head.out.extend_from_slice(&MAGIC);
        head.u16(SUITE_IMAGE_VERSION);
        head.u16(0);
        head.count(SECTION_COUNT)?;
        let mut offset = HEADER;
        for (kind, body) in SECTIONS.iter().zip(&bodies) {
            head.u32(*kind);
            head.count(offset)?;
            head.count(body.len())?;
            offset += body.len();
        }
        for body in &bodies {
            head.out.extend_from_slice(body);
        }
        Ok(head.out)
    }

    /// The image `bytes` hold. Refused where they are not a whole image of the
    /// version this build writes, or where a number names what is not there.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ImageError> {
        let mut header = Reader::new(bytes, &[]);
        if header.take(MAGIC.len())? != MAGIC {
            return Err(malformed("the magic number"));
        }
        let version = header.u16()?;
        if version != SUITE_IMAGE_VERSION {
            return Err(malformed(format!(
                "version {version}, where {SUITE_IMAGE_VERSION} is read"
            )));
        }
        if header.u16()? != 0 {
            return Err(malformed("unknown flags"));
        }
        if header.u32()? as usize != SECTION_COUNT {
            return Err(malformed("the number of sections"));
        }
        let mut bodies: [&[u8]; SECTION_COUNT] = [&[]; SECTION_COUNT];
        let mut expected = HEADER;
        for (kind, body) in SECTIONS.iter().zip(bodies.iter_mut()) {
            if header.u32()? != *kind {
                return Err(malformed("the order of the sections"));
            }
            let offset = header.u32()? as usize;
            let length = header.u32()? as usize;
            if offset != expected {
                return Err(malformed("a section is not where the one before ends"));
            }
            let end = offset
                .checked_add(length)
                .ok_or_else(|| malformed("a section's length"))?;
            *body = bytes
                .get(offset..end)
                .ok_or_else(|| malformed("a section runs past the end"))?;
            expected = end;
        }
        if expected != bytes.len() {
            return Err(malformed("bytes after the last section"));
        }

        let mut table = Reader::new(bodies[0], &[]);
        let strings = table.list(|r| {
            let length = r.u32()? as usize;
            std::str::from_utf8(r.take(length)?)
                .map(str::to_string)
                .map_err(|_| malformed("a string that is not UTF-8"))
        })?;
        table.end()?;

        let mut section = Reader::new(bodies[1], &strings);
        let provenance = Provenance {
            generator: section.string()?,
            documents: section.string()?,
        };
        section.end()?;
        let mut section = Reader::new(bodies[2], &strings);
        let types = section.list(Reader::descriptor)?;
        section.end()?;
        let mut section = Reader::new(bodies[3], &strings);
        let components = section.list(Reader::component)?;
        section.end()?;
        let mut section = Reader::new(bodies[4], &strings);
        let configurations = section.list(Reader::configuration)?;
        section.end()?;
        let mut section = Reader::new(bodies[5], &strings);
        let test_cases = section.list(Reader::test_case)?;
        section.end()?;
        let mut section = Reader::new(bodies[6], &strings);
        let suite = section.option(Reader::suite)?;
        section.end()?;
        let mut section = Reader::new(bodies[7], &strings);
        let templates = section.list(Reader::template_table)?;
        section.end()?;

        let image = SuiteImage {
            provenance,
            types,
            components,
            configurations,
            test_cases,
            suite,
            templates,
        };
        image.check()?;
        Ok(image)
    }

    /// Every number a table holds names what is there, of the kind the table
    /// needs. A descriptor names only descriptors before it, so no walk of a
    /// type loops.
    fn check(&self) -> Result<(), ImageError> {
        let check = |ok: bool, what: &str| {
            if ok {
                Ok(())
            } else {
                Err(malformed(what))
            }
        };
        let record = |number: u32| {
            matches!(
                self.types.get(number as usize),
                Some(TypeDescriptor::Record { .. })
            )
        };
        let typed = |number: u32| (number as usize) < self.types.len();

        for (own, descriptor) in self.types.iter().enumerate() {
            let before = |number: u32| (number as usize) < own;
            let ok = match descriptor {
                TypeDescriptor::Bool
                | TypeDescriptor::Int(_)
                | TypeDescriptor::Float { .. }
                | TypeDescriptor::Text { .. }
                | TypeDescriptor::Bytes { .. }
                | TypeDescriptor::Enum { .. } => true,
                TypeDescriptor::Record { fields, .. } => fields.iter().all(|(_, ty)| before(*ty)),
                TypeDescriptor::Union {
                    tag_enum, cases, ..
                } => {
                    before(*tag_enum)
                        && matches!(
                            self.types.get(*tag_enum as usize),
                            Some(TypeDescriptor::Enum { .. })
                        )
                        && cases
                            .iter()
                            .filter_map(|case| case.record)
                            .all(|number| before(number) && record(number))
                }
                TypeDescriptor::Optional { elem } | TypeDescriptor::List { elem, .. } => {
                    before(*elem)
                }
            };
            check(ok, "a type that names what is not there")?;
        }

        for component in &self.components {
            check(
                component
                    .program
                    .variables
                    .iter()
                    .all(|(_, start)| match start {
                        VariableStart::Value(_) => true,
                        VariableStart::Parameter(ty) => typed(*ty),
                    }),
                "a variable of a module parameter of a type that is not there",
            )?;
        }
        for configuration in &self.configurations {
            let component_type =
                |number: u32| (number as usize) < configuration.component_types.len();
            check(
                component_type(configuration.mtc)
                    && configuration.ptcs.iter().all(|(_, ty)| component_type(*ty))
                    && configuration
                        .component_types
                        .iter()
                        .all(|ty| (ty.component as usize) < self.components.len()),
                "a configuration that names a component that is not there",
            )?;
            for port in &configuration.system_ports {
                check(
                    port.inputs
                        .iter()
                        .chain(&port.outputs)
                        .all(|message| record(message.record))
                        && port.parameters.iter().all(|parameter| typed(parameter.ty)),
                    "a system port that names a type that is not there",
                )?;
            }
        }
        check(
            self.test_cases
                .iter()
                .all(|case| (case.configuration as usize) < self.configurations.len()),
            "a test case that names a configuration that is not there",
        )?;
        if let Some(suite) = &self.suite {
            check(
                suite.parameters.iter().all(|parameter| typed(parameter.ty)),
                "a module parameter of a type that is not there",
            )?;
            for execute in &suite.executes {
                check(
                    (execute.test_case as usize) < self.test_cases.len()
                        && execute
                            .selection
                            .as_ref()
                            .is_none_or(|selection| selects(selection, suite.features.len())),
                    "an execution that names what is not there",
                )?;
            }
        }
        let mut names = std::collections::BTreeSet::new();
        for template in &self.templates {
            check(
                names.insert(template.name.as_str()),
                "two templates of one name",
            )?;
        }
        for template in &self.templates {
            let mut named = Vec::new();
            template.matcher.templates(&mut named);
            check(
                typed(template.ty)
                    && template.parameters.iter().all(|(_, ty)| typed(*ty))
                    && named.iter().all(|name| names.contains(name)),
                "a template that names what is not there",
            )?;
        }
        Ok(())
    }
}

/// Whether every feature `selection` names is one of `features`.
fn selects(selection: &ImageSelection, features: usize) -> bool {
    match selection {
        ImageSelection::Feature(number) => (*number as usize) < features,
        ImageSelection::All(parts) | ImageSelection::Any(parts) => {
            parts.iter().all(|part| selects(part, features))
        }
    }
}
