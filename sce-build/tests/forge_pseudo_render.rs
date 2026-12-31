// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The pseudocode rendering is total for the kinds it claims, and names
//! the kinds it does not.
//!
//! What these tests are FOR: the rendering exists so that a human who
//! approves it has approved the document. A renderer that drops a field
//! produces a text that reads perfectly well and is not the document,
//! and no compiler catches that. So the two algorithm/procedure tests
//! below are written as whole-output comparisons rather than as
//! `contains` assertions — a `contains` test passes on a rendering that
//! has silently lost the line after the one it looked for.

use sce_build::forge::iteration_bound::IterationBound;
use sce_build::forge::model::{
    AdmissionSetDecl, AlgorithmConst, AlgorithmConstType, AlgorithmModel, AlgorithmParam,
    AlgorithmSignature, AlgorithmStmt, AlgorithmValueType, BackpressurePolicy, BitSize,
    BoundedCollectionModel, BufferPoolModel, BufferPoolVariant, CachePolicy, CallArg,
    CapacitySource, CodecField, CodecModel, CodecTestVector, CodecVariant, CollectionOrdering,
    ConcurrencyMode, ConditionModel, DecodedField, DecodedFieldValue, DecodedValue, Direction,
    Endian, EnumModel, EnumVariant, EventSchemaModel, FilterModel, FilterType, FlagDef, FlagInput,
    FoldBody, ForgeDocument, ForgeField, InboxConfig, InterpolationAxis, InterpolationMethod,
    InterpolationModel, LinkClass, LinkInboundEvent, LinkInstances, LinkModel, LinkOutboundEvent,
    LinkRowInput, LinkTransmit, LookupEntry, LookupModel, MissPolicy, ObserverModel, OutOfBounds,
    OverflowPolicy, PeekByteSpec, PoolSharing, PresentIfAtom, PresentIfPredicate, PresentIfScope,
    ProcedureAssign, ProcedureDoneParam, ProcedureHelper, ProcedureModel, ProcedureSendAction,
    ProcedureState, ProcedureTransition, RangeRule, RateOfChangeRule, ReassemblyConfig, SceType,
    SetBodyDecl, TestVector, TestVectorArg, TestVectorValue, ThresholdMonitor, TimerModel,
    TlvAdmission, TlvEntryFlagBind, TlvEntryId, TlvKnown, TlvRepeat, TlvReserved,
    TlvTerminateStrategy, TransformModel, ValidatorModel, ValidatorRules, ValueRange, VariantArm,
    WorkerModel,
};
use sce_build::forge::pseudo::{render, Unsupported};
use sce_build::forge::unpseudo;
use sce_build::forge::value_type::{Bound, ValueType};
use sce_build::provenance::RequirementId;

fn field(id: &str, t: SceType, dir: Direction) -> ForgeField {
    ForgeField {
        id: id.to_string(),
        sce_type: t,
        direction: dir,
        expr: None,
        expr_spelling: None,
        expr_splices: None,
        quantity: None,
        max_size: None,
        limit: None,
        default_covers: Vec::new(),
        retain: None,
        initial: None,
        initial_spelling: None,
        since: None,
        optional_since: None,
        default: None,
        default_spelling: None,
        sensitivity: None,
        valid_time: false,
        link: None,
        lent: false,
        line: None,
    }
}

/// Every statement form, every const form, and a test vector — one
/// document, compared whole.
#[test]
fn an_algorithm_renders_every_form_it_can_carry() {
    let m = AlgorithmModel {
        name: "crc".to_string(),
        signature: AlgorithmSignature {
            params: vec![
                AlgorithmParam {
                    name: "data".to_string(),
                    sce_type: AlgorithmValueType::Bytes { max: None },
                    type_spelling: None,
                    inout: false,
                    inout_spelling: None,
                    bound: Some(Bound::of(64)),
                },
                AlgorithmParam {
                    name: "seed".to_string(),
                    sce_type: AlgorithmValueType::Scalar(SceType::Uint16),
                    type_spelling: None,
                    inout: false,
                    inout_spelling: None,
                    bound: None,
                },
            ],
            return_type: Some(AlgorithmValueType::Bytes {
                max: Some(Bound::of(64)),
            }),
            may_fail: false,
            evaluated_at_build: false,
            ensures: Vec::new(),
            budget: None,
            exemptions: Vec::new(),
        },
        consts: vec![
            AlgorithmConst {
                name: "POLY".to_string(),
                sce_type: AlgorithmConstType::Scalar(SceType::Uint16),
                init: Some("0x1021".to_string()),
                init_spelling: None,
                fold: None,
                compute_at_build: false,
                line: None,
            },
            AlgorithmConst {
                name: "RATE".to_string(),
                sce_type: AlgorithmConstType::from_attr("decimal(4, 3)")
                    .expect("a type a constant may be of"),
                init: Some("0.025".to_string()),
                init_spelling: None,
                fold: None,
                compute_at_build: false,
                line: None,
            },
            AlgorithmConst {
                name: "TABLE".to_string(),
                sce_type: AlgorithmConstType::Array {
                    elem: SceType::Uint16,
                    len: 4,
                },
                init: None,
                init_spelling: None,
                fold: Some(FoldBody {
                    range_start: 0,
                    range_end: 4,
                    iter_var: "i".to_string(),
                    elem_type: SceType::Uint16,
                    body: vec![AlgorithmStmt::Var {
                        name: "acc".to_string(),
                        name_spelling: None,
                        sce_type: AlgorithmValueType::Scalar(SceType::Uint16),
                        init: Some("i".to_string()),
                        type_spelling: None,
                        init_spelling: None,
                        capacity_spelling: None,
                    }],
                    yield_expr: "acc".to_string(),
                    yield_spelling: None,
                }),
                compute_at_build: true,
                line: None,
            },
        ],
        body: vec![
            AlgorithmStmt::Var {
                name: "out".to_string(),
                name_spelling: None,
                sce_type: AlgorithmValueType::Bytes {
                    max: Some(Bound::of(32)),
                },
                init: None,
                type_spelling: None,
                init_spelling: None,
                capacity_spelling: None,
            },
            AlgorithmStmt::Assign {
                target: "crc".to_string(),
                target_spelling: None,
                expr: "seed".to_string(),
                expr_spelling: None,
            },
            AlgorithmStmt::Append {
                target: "out".to_string(),
                target_spelling: None,
                expr: "crc".to_string(),
                expr_spelling: None,
            },
            AlgorithmStmt::If {
                cond: "crc > 0".to_string(),
                cond_spelling: None,
                then_body: vec![AlgorithmStmt::Return {
                    expr: Some("out".to_string()),
                    expr_spelling: None,
                }],
                else_body: Some(vec![AlgorithmStmt::Return {
                    expr: None,
                    expr_spelling: None,
                }]),
                else_location: None,
            },
            AlgorithmStmt::While {
                cond: "crc != 0".to_string(),
                cond_spelling: None,
                body: vec![AlgorithmStmt::Call {
                    target: "step".to_string(),
                    target_spelling: None,
                    args: ["crc", "1"]
                        .into_iter()
                        .map(|expr| CallArg {
                            expr: expr.to_string(),
                            spelling: None,
                        })
                        .collect(),
                    args_spelling: None,
                }],
                max_iter: IterationBound::of(16),
            },
            AlgorithmStmt::Foreach {
                item: "b".to_string(),
                source: "data".to_string(),
                source_spelling: None,
                key: None,
                key_spelling: None,
                body: vec![AlgorithmStmt::Assign {
                    target: "crc".to_string(),
                    target_spelling: None,
                    expr: "crc ^ b".to_string(),
                    expr_spelling: None,
                }],
            },
            AlgorithmStmt::Return {
                expr: Some("out".to_string()),
                expr_spelling: None,
            },
        ],
        test_vectors: vec![TestVector {
            // One argument per parameter: the byte string in hex, and the
            // number as its author spelled it.
            args: vec![
                TestVectorArg {
                    param: "data".to_string(),
                    value: TestVectorValue::Bytes(vec![0x01, 0xff]),
                    value_text: String::new(),
                },
                TestVectorArg {
                    param: "seed".to_string(),
                    value: TestVectorValue::Uint(0x1D0F),
                    value_text: "0x1D0F".to_string(),
                },
            ],
            value: TestVectorValue::Uint(10673),
            // The author's spelling, hex as every fixture writes it.
            value_text: "0x29B1".to_string(),
            source_line: 12,
        }],
        source_location: None,
    };

    let expected = "\
algorithm crc(data: bytes[64], seed: uint16) -> bytes returns-max 64
  const POLY: uint16 = 0x1021
  const RATE: decimal(4, 3) = 0.025
  const TABLE: array<uint16, 4> = fold i in 0..4 -> uint16:
    var acc: uint16 = i
    yield acc
  var out: bytes cap 32
  crc = seed
  append out <- crc
  if crc > 0:
    return out
  else:
    return
  while max 16 crc != 0:
    call step:
      arg crc
      arg 1
  foreach b in data:
    crc = crc ^ b
  return out
  test data=bytes:0x01ff seed=uint:0x1D0F -> uint:0x29B1 @line 12
";

    assert_eq!(render(&ForgeDocument::Algorithm(m)).unwrap(), expected);
}

/// Every field clause, both state keywords, and both transition shapes.
#[test]
fn a_procedure_renders_every_form_it_can_carry() {
    let mut payload = field("payload", SceType::Bytes, Direction::In);
    payload.max_size = Some(64);

    let mut counter = field("counter", SceType::Uint16, Direction::Internal);
    counter.expr = Some("0".to_string());
    counter.retain = Some("nvm".to_string());
    counter.initial = Some("7".to_string());
    counter.default_covers = vec!["A".to_string(), "B".to_string()];

    let m = ProcedureModel {
        name: "unlock".to_string(),
        inputs: vec![field("seed", SceType::Uint32, Direction::In), payload],
        internals: vec![counter],
        helpers: vec![ProcedureHelper {
            name: "computeKey".to_string(),
            args: vec![SceType::Uint32, SceType::Bytes],
            returns: SceType::Bytes,
            returns_max_size: Some(8),
        }],
        initial: "request".to_string(),
        states: vec![
            ProcedureState {
                id: "request".to_string(),
                is_final: false,
                transitions: vec![
                    ProcedureTransition {
                        target: "granted".to_string(),
                        cond: Some("counter < 3".to_string()),
                        cond_spelling: None,
                        event: Some("reply".to_string()),
                        assigns: vec![ProcedureAssign {
                            location: "counter".to_string(),
                            location_spelling: None,
                            expr: "counter + 1".to_string(),
                            expr_spelling: None,
                        }],
                        line: Some(9),
                    },
                    ProcedureTransition {
                        target: "denied".to_string(),
                        cond: None,
                        cond_spelling: None,
                        event: None,
                        assigns: Vec::new(),
                        line: None,
                    },
                ],
                on_entry_sends: vec![ProcedureSendAction {
                    service: "diag".to_string(),
                    subfunc: Some("0x27".to_string()),
                    addr: Some("seed".to_string()),
                    addr_spelling: None,
                    payload: Some("computeKey(seed, payload)".to_string()),
                    payload_spelling: None,
                    response_max_size: Some(16),
                }],
                done_params: Vec::new(),
                line: None,
            },
            ProcedureState {
                id: "granted".to_string(),
                is_final: true,
                transitions: Vec::new(),
                on_entry_sends: Vec::new(),
                done_params: vec![ProcedureDoneParam {
                    name: "key".to_string(),
                    expr: "counter".to_string(),
                    expr_spelling: None,
                }],
                line: None,
            },
        ],
        source_location: None,
    };

    let expected = "\
procedure unlock initial request
  in seed: uint32
  in payload: bytes max-size 64
  internal counter: uint16 retain nvm initial 7 default-covers A B = 0
  helper computeKey(uint32, bytes) -> bytes returns-max 8
  state request:
    send diag:
      subfunc 0x27
      addr seed
      payload computeKey(seed, payload)
      response-max 16
    on reply -> granted when counter < 3
      counter = counter + 1
    -> denied
  final granted:
    done key = counter
";

    assert_eq!(render(&ForgeDocument::Procedure(m)).unwrap(), expected);
}

/// A newline inside an author string must not become a line of its own.
///
/// This is the hazard `comment_text` was built for, measured there on
/// generated comments: an id or expression is opaque by contract and may
/// carry anything, including a newline the author wrote as `&#10;`.
/// Here the damage would be structural — the grammar reads indentation,
/// so an injected line is an injected statement.
#[test]
fn a_newline_in_an_expression_does_not_become_a_line() {
    let m = AlgorithmModel {
        name: "hostile".to_string(),
        signature: AlgorithmSignature {
            params: Vec::new(),
            return_type: None,
            may_fail: false,
            evaluated_at_build: false,
            ensures: Vec::new(),
            budget: None,
            exemptions: Vec::new(),
        },
        consts: Vec::new(),
        body: vec![AlgorithmStmt::Assign {
            target: "a".to_string(),
            target_spelling: None,
            expr: "1\n  return 0".to_string(),
            expr_spelling: None,
        }],
        test_vectors: Vec::new(),
        source_location: None,
    };

    let rendered = render(&ForgeDocument::Algorithm(m)).unwrap();
    assert_eq!(
        rendered.lines().count(),
        2,
        "one header plus one statement; got:\n{rendered}"
    );
    assert!(
        rendered.contains("a = 1\\x0A  return 0"),
        "the newline should survive as an escape, not as a line break; got:\n{rendered}"
    );
}

/// A refusal names the construct, not just the kind.
///
/// Every kind renders now, so the only refusal left is per document.
/// The message has to say WHICH construct: it once said the kind was
/// unrendered while every kind rendered and the document simply carried
/// an `<invoke>`, which sends the reader to the wrong question.
///
/// The case used here is the invariant the invoke rendering rests on —
/// the rendering walks the states and skips the root's flat index, so
/// an invoke the index holds and no state owns must refuse rather than
/// vanish.
#[test]
fn a_refusal_names_the_construct_that_stopped_it() {
    let mut model = sce_build::model::SCXMLModel {
        name: "m".to_string(),
        ..Default::default()
    };
    model.invokes.push(sce_build::model::Invoke::Unsupported(
        sce_build::model::UnsupportedInvokeInfo::default(),
    ));

    let doc = ForgeDocument::Statechart(Box::new(model));
    assert_eq!(
        render(&doc).unwrap_err(),
        Unsupported {
            kind: "statechart",
            feature: "an <invoke> no state owns",
        }
    );
    let said = render(&doc).unwrap_err().to_string();
    assert!(
        said.contains("carries an <invoke> no state owns")
            && said.contains("refused rather than abbreviated"),
        "the refusal must name the construct; got: {said}"
    );
}

/// Every invoke shape, with the optional fields filled.
///
/// Also the guard against the defect this test was written after: the
/// model keeps each invoke twice — on its state and in a flat index on
/// the root — and rendering both printed every `<invoke>` a second
/// time. The expected text below has one of each.
#[test]
fn each_invoke_shape_renders_once_and_whole() {
    use sce_build::model::{
        HybridInvokeInfo, Invoke, InvokeBase, InvokeSessionCommon, MeshRpcInvokeInfo,
        MeshRpcTarget, ScxmlInvokeInfo, State, UnsupportedInvokeInfo,
    };

    let base = |id: &str| InvokeBase {
        invoke_id: id.to_string(),
        idlocation: "where".to_string(),
        params: vec![sce_build::model::Param {
            name: "p".to_string(),
            expr: "1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let common = |id: &str| InvokeSessionCommon {
        base: base(id),
        autoforward: true,
        ..Default::default()
    };

    let mut state = State {
        id: "s0".to_string(),
        ..Default::default()
    };
    state.invokes = vec![
        Invoke::Scxml(ScxmlInvokeInfo {
            common: common("i1"),
            src: "child.scxml".to_string(),
            namelist: "a b".to_string(),
            finalize_content: "v = 1".to_string(),
            remote_mesh_target: Some("ecu2".to_string()),
            remote_mesh_transport: Some("someip".to_string()),
            ..Default::default()
        }),
        Invoke::Hybrid(HybridInvokeInfo {
            common: common("i2"),
            srcexpr: "pick()".to_string(),
            srcexpr_spelling: None,
            contentexpr: "body()".to_string(),
            contentexpr_spelling: None,
            candidates: ["a.scxml", "b.scxml"]
                .iter()
                .map(|p| sce_build::model::InvokeCandidate::from_path(p).unwrap())
                .collect(),
            namelist: "seed".to_string(),
            ..HybridInvokeInfo::default()
        }),
        Invoke::MeshRpc(MeshRpcInvokeInfo {
            base: base("i3"),
            target: MeshRpcTarget::SrcExpr {
                srcexpr: "peer()".to_string(),
            },
            mesh_event: "ping".to_string(),
            deadline_ms: Some(250),
            ..MeshRpcInvokeInfo::default()
        }),
        Invoke::Unsupported(UnsupportedInvokeInfo {
            base: base("i4"),
            invoke_type: "http".to_string(),
            src: "http://x".to_string(),
            srcexpr: "where()".to_string(),
            namelist: "a b".to_string(),
            content: "<ask>now</ask>".to_string(),
            contentexpr: "body()".to_string(),
            host_served: true,
            request_schema: "AskRequest".to_string(),
            result_schema: "AskResult".to_string(),
            request_schema_at: None,
            result_schema_at: None,
            ..UnsupportedInvokeInfo::default()
        }),
    ];

    let mut m = sce_build::model::SCXMLModel {
        name: "m".to_string(),
        initial: "s0".to_string(),
        ..Default::default()
    };
    // The flat index the root keeps; `statechart_gap` requires it to
    // agree with what the states own, and the rendering walks only the
    // states.
    m.invokes = state.invokes.clone();
    m.states.insert("s0".to_string(), state);

    let expected = "\
machine m (datamodel: ecmascript, initial: s0)
  state s0:
    invoke i1:
      id-into where
      param p = 1
      type scxml
      autoforward
      src child.scxml
      namelist a b
      mesh-target ecu2
      mesh-transport someip
      finalize v = 1
    invoke i2:
      id-into where
      param p = 1
      type hybrid
      autoforward
      srcexpr pick()
      contentexpr body()
      candidates a.scxml b.scxml
      namelist seed
    invoke i3:
      id-into where
      param p = 1
      type mesh-rpc
      target srcexpr peer()
      event ping
      deadline 250ms
    invoke i4:
      id-into where
      param p = 1
      type http
      src http://x
      srcexpr where()
      namelist a b
      content <ask>now</ask>
      contentexpr body()
      host-served
      request AskRequest
      result AskResult
";

    assert_eq!(
        render(&ForgeDocument::Statechart(Box::new(m))).unwrap(),
        expected
    );
}

/// The two constructs that carry a derived index beside them.
///
/// `<sce:context>` sits next to `context_object_ids`, filled by the
/// parser from the same elements, and `<sce:on-sample>` next to
/// `on_sample_links`, filled by the analyzer from the same blocks.
/// Rendering the index too would print each one twice — the defect the
/// invoke rendering was caught doing, which is why both are asserted
/// whole here rather than by `contains`.
#[test]
fn a_context_object_and_an_on_sample_block_render_once() {
    use sce_build::model::{ContextObject, OnSampleNode, State};

    let mut state = State {
        id: "s0".to_string(),
        ..Default::default()
    };
    state.on_sample_blocks = vec![
        OnSampleNode {
            link: "l2".to_string(),
            event: "late".to_string(),
            callback: None,
            document_order: 2,
        },
        OnSampleNode {
            link: "l1".to_string(),
            event: "early".to_string(),
            callback: Some("cb".to_string()),
            document_order: 1,
        },
    ];

    let mut m = sce_build::model::SCXMLModel {
        name: "m".to_string(),
        initial: "s0".to_string(),
        ..Default::default()
    };
    m.context_objects.push(ContextObject {
        id: "hw".to_string(),
        cpp_type: "Hardware".to_string(),
        cpp_include: "hw.h".to_string(),
        kt_type: "Hw".to_string(),
    });
    m.context_object_ids.insert("hw".to_string());
    m.on_sample_links.insert("l1".to_string());
    m.states.insert("s0".to_string(), state);

    assert_eq!(
        render(&ForgeDocument::Statechart(Box::new(m))).unwrap(),
        "\
machine m (datamodel: ecmascript, initial: s0)
  context hw cpp-type Hardware cpp-include hw.h kt-type Hw
  state s0:
    on sample l1 event early callback cb
    on sample l2 event late
"
    );
}

/// A document with nothing unrendered is rendered, not refused.
///
/// The companion to the test above, and the reason it is here: a
/// `statechart_gap` that answered `Some` for everything would satisfy
/// that assertion while rendering no statechart at all.
#[test]
fn a_statechart_without_a_gap_is_rendered() {
    let model = sce_build::parser::SCXMLParser::new()
        .parse_string(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                      datamodel="ecmascript" initial="s0">
                 <datamodel><data id="v" expr="0"/></datamodel>
                 <state id="s0">
                   <onentry><raise event="go"/></onentry>
                   <transition event="go" cond="v == 0" target="done"/>
                 </state>
                 <final id="done"/>
               </scxml>"#,
            "m",
        )
        .expect("the test's own document must parse");

    assert_eq!(
        render(&ForgeDocument::Statechart(Box::new(model))).unwrap(),
        "\
machine m (datamodel: ecmascript, initial: s0, binding: early)
  data v = 0
  state s0:
    on entry:
      raise go
    on go -> done when v == 0
  final done:
"
    );
}

/// The rendering is a pure function of the model.
///
/// ⚠ Weak on its own — two calls in one process would agree even if the
/// module read a hash-ordered container, because the seed is per
/// process. It is here for the other half: it fails if the renderer ever
/// reads a clock or a counter, which is the cheap mistake. The
/// container question is answered structurally instead — the module
/// holds no map at all.
#[test]
fn two_renderings_of_one_model_agree() {
    let m = AlgorithmModel {
        name: "stable".to_string(),
        signature: AlgorithmSignature {
            params: vec![AlgorithmParam {
                name: "x".to_string(),
                sce_type: AlgorithmValueType::Scalar(SceType::Uint8),
                type_spelling: None,
                inout: false,
                inout_spelling: None,
                bound: None,
            }],
            return_type: Some(AlgorithmValueType::Scalar(SceType::Uint8)),
            may_fail: false,
            evaluated_at_build: false,
            ensures: Vec::new(),
            budget: None,
            exemptions: Vec::new(),
        },
        consts: Vec::new(),
        body: vec![AlgorithmStmt::Return {
            expr: Some("x".to_string()),
            expr_spelling: None,
        }],
        test_vectors: Vec::new(),
        source_location: None,
    };
    let doc = ForgeDocument::Algorithm(m);
    assert_eq!(render(&doc).unwrap(), render(&doc).unwrap());
}

/// Each declarative kind, with every optional field populated.
///
/// Whole-output comparisons again, and for these kinds the reason is
/// sharper than elsewhere: their documents ARE their models — no
/// backend-derived field, nothing the parser computed — so a field
/// missing from the output is a field missing from the review, with
/// nothing downstream to notice.
#[test]
fn each_declarative_kind_renders_every_field_it_can_carry() {
    let cond = ConditionModel {
        name: "hot".to_string(),
        inputs: vec![field("t", SceType::Float64, Direction::In)],
        expr: "t > 90".to_string(),
        expr_spelling: None,
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Condition(cond)).unwrap(),
        "condition hot\n  in t: float64\n  when t > 90\n"
    );

    let mut out_field = field("c", SceType::Float64, Direction::Out);
    out_field.expr = Some("f * 2".to_string());
    let tr = TransformModel {
        name: "scale".to_string(),
        inputs: vec![field("f", SceType::Uint16, Direction::In)],
        outputs: vec![out_field],
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Transform(tr)).unwrap(),
        "transform scale\n  in f: uint16\n  out c: float64 = f * 2\n"
    );

    let val = ValidatorModel {
        name: "plaus".to_string(),
        inputs: vec![field("v", SceType::Int32, Direction::In)],
        rules: ValidatorRules {
            ranges: vec![RangeRule {
                id: "v".to_string(),
                min: Some("-10".to_string()),
                max: Some("10".to_string()),
                min_text: String::new(),
                max_text: String::new(),
            }],
            rate_of_changes: vec![RateOfChangeRule {
                id: "v".to_string(),
                max_delta: "5".to_string(),
                sample_interval_ms: 100,
            }],
            plausibility: Some("v != 0".to_string()),
            plausibility_spelling: None,
        },
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Validator(val)).unwrap(),
        "validator plaus\n  in v: int32\n  range v min -10 max 10\n  \
         rate v max-delta 5 interval 100ms\n  plausibility v != 0\n"
    );

    let ev = EventSchemaModel {
        name: "tick".to_string(),
        event_name: "bus.tick".to_string(),
        fields: vec![field("seq", SceType::Uint8, Direction::In)
            .with_type(ValueType::Scalar(SceType::Uint8))],
        payload_none: false,
        datamodel_markers: Vec::new(),
        revision: None,
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::EventSchema(ev)).unwrap(),
        "event-schema tick event bus.tick\n  in seq: uint8\n"
    );
    // An optional field (docs/adr/0055) is written by the type it declares.
    let due = EventSchemaModel {
        name: "due".to_string(),
        event_name: "item.due".to_string(),
        fields: vec![
            field("due", SceType::Int64, Direction::In).with_type(ValueType::Optional {
                elem: Box::new(ValueType::Scalar(SceType::Int64)),
            }),
        ],
        payload_none: false,
        datamodel_markers: Vec::new(),
        revision: None,
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::EventSchema(due)).unwrap(),
        "event-schema due event item.due\n  in due: optional<int64>\n"
    );
    // A field of any type is written by its type, every bound inside it
    // (docs/adr/0086): a list of texts reads back as the type it is.
    let batch = EventSchemaModel {
        name: "batch".to_string(),
        event_name: "batch.sent".to_string(),
        fields: vec![
            field("tags", SceType::Uint8, Direction::In).with_type(ValueType::List {
                elem: Box::new(ValueType::Text { max: Bound::of(8) }),
                max: Bound::named("batch_tags", 4),
            }),
        ],
        payload_none: false,
        datamodel_markers: Vec::new(),
        revision: None,
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::EventSchema(batch)).unwrap(),
        "event-schema batch event batch.sent\n  in tags: list<string[8]>[batch_tags=4]\n"
    );

    let en = EnumModel {
        name: "nrc".to_string(),
        underlying_type: SceType::Uint8,
        variants: vec![EnumVariant {
            name: "reject".to_string(),
            value: 16,
            // The spelling is a field this model carries, so this
            // whole-output case carries it: a wire key written `0x10`
            // must not reach the page as `16`.
            value_text: "0x10".to_string(),
            text: None,
            since: None,
            source_line: Some(29),
        }],
        strict_variants: true,
        revision: None,
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Enum(en.clone())).unwrap(),
        "enum nrc: uint8 strict\n  variant reject = 0x10 @line 29\n"
    );
    // A text of the variant's own follows the value and comes before the line
    // (docs/adr/0015).
    let mut texted = en.clone();
    texted.variants[0].text = Some("REJECT-ALL".to_string());
    assert_eq!(
        render(&ForgeDocument::Enum(texted)).unwrap(),
        "enum nrc: uint8 strict\n  variant reject = 0x10 text REJECT-ALL @line 29\n"
    );
    // An enum that grew (docs/adr/0044): its revision is the first line under
    // the head, and a variant a later revision added says which, after its
    // text and before its line.
    let mut grown = en;
    grown.revision = Some(2);
    grown.variants[0].text = Some("REJECT-ALL".to_string());
    grown.variants[0].since = Some(2);
    assert_eq!(
        render(&ForgeDocument::Enum(grown)).unwrap(),
        "enum nrc: uint8 strict\n  revision 2\n  variant reject = 0x10 text REJECT-ALL since 2 @line 29\n"
    );

    let ti = TimerModel {
        name: "sched".to_string(),
        period_us: 2_000_000,
        reset_on_event: Some("beat".to_string()),
        cancel_on_state_exit: Some("idle".to_string()),
        fire_event: "tick".to_string(),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Timer(ti)).unwrap(),
        "timer sched period 2000000us fire tick reset-on beat cancel-on-exit idle\n"
    );

    let lk = LookupModel {
        name: "gear".to_string(),
        input: field("raw", SceType::Uint8, Direction::In),
        output: field("name", SceType::String, Direction::Out),
        entries: vec![LookupEntry {
            key: "0".to_string(),
            value: "PARK".to_string(),
            requirements: vec![RequirementId("REQ-1".to_string())],
        }],
        miss_policy: MissPolicy::Default("NEUTRAL".to_string()),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Lookup(lk)).unwrap(),
        "lookup gear\n  in raw: uint8\n  out name: string\n  \
         0 -> PARK req REQ-1\n  miss default NEUTRAL\n"
    );
}

/// The four signal-shaped kinds, with every optional field populated.
#[test]
fn each_signal_kind_renders_every_field_it_can_carry() {
    let fi = FilterModel {
        name: "smooth".to_string(),
        input: field("raw", SceType::Float64, Direction::In),
        output: field("out", SceType::Float64, Direction::Out),
        filter_type: FilterType::LowPass,
        window: Some(4),
        alpha: Some(0.25),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Filter(fi)).unwrap(),
        "filter smooth low-pass window 4 alpha 0.25\n  \
         in raw: float64\n  out out: float64\n"
    );

    let ob = ObserverModel {
        name: "heat".to_string(),
        inputs: vec![field("t", SceType::Float64, Direction::In)],
        monitors: vec![ThresholdMonitor {
            id: "alarm".to_string(),
            enter_expr: "t > 110".to_string(),
            enter_spelling: None,
            leave_expr: Some("t < 100".to_string()),
            leave_spelling: None,
            on_enter: "raise".to_string(),
            on_leave: Some("clear".to_string()),
        }],
        event_domain: Some("diag".to_string()),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Observer(ob)).unwrap(),
        // A block, not a line: `enter` and `leave` carry author
        // expressions, and two free-text values on one line have no
        // unambiguous split.
        "observer heat domain diag\n  in t: float64\n  monitor alarm:\n    \
         on-enter raise\n    on-leave clear\n    enter t > 110\n    leave t < 100\n"
    );

    let ip = InterpolationModel {
        name: "map".to_string(),
        inputs: vec![field("rpm", SceType::Uint16, Direction::In)],
        output: field("ms", SceType::Float64, Direction::Out),
        method: InterpolationMethod::Linear,
        out_of_bounds: OutOfBounds::Extrapolate,
        axes: vec![InterpolationAxis {
            input_id: "rpm".to_string(),
            breakpoints: vec![800.0, 1200.5],
        }],
        values: vec![2.1, 4.5],
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Interpolation(ip)).unwrap(),
        "interpolation map method linear out-of-bounds extrapolate\n  \
         in rpm: uint16\n  out ms: float64\n  \
         axis rpm breakpoints 800 1200.5\n  values 2.1 4.5\n"
    );

    let bc = BoundedCollectionModel {
        name: "table".to_string(),
        element_type: "entry".to_string(),
        capacity: CapacitySource::DeployKey {
            key: "tables.max".to_string(),
        },
        index_by: Some("id".to_string()),
        on_overflow: OverflowPolicy::OldestWins,
        ordering: CollectionOrdering::SortedByIndex,
        concurrency: ConcurrencyMode::MultiWriter,
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::BoundedCollection(bc)).unwrap(),
        "bounded-collection table of entry capacity deploy-key tables.max \
         overflow oldest-wins ordering sorted-by-index concurrency \
         multi-writer index-by id\n"
    );
}

/// The codec kind, with every optional field of its widest type set.
///
/// `CodecField` carries nineteen fields, which is why the rendering is
/// a block rather than a line and why this assertion is written whole:
/// with nineteen optionals, a `contains` check would pass while most of
/// them were missing.
#[test]
fn a_codec_renders_every_field_it_can_carry() {
    let f = CodecField {
        id: "payload".to_string(),
        line: None,
        sce_type: SceType::Bytes,
        byte_offset: 4,
        bit_offset: Some(2),
        bit_size: BitSize::TlvChain {
            max_depth: Some(3),
            terminate_on: TlvTerminateStrategy::EntryFlag {
                flag_name: "more".to_string(),
            },
            entry_id: Some(TlvEntryId {
                carrier: Some("ctl".to_string()),
                name: "kind".to_string(),
                except: Vec::new(),
            }),
            // Two binds, in the order the author wrote them: the first with
            // its hex spelling, the second as the model computes it, which is
            // what the fallback prints when no spelling is kept.
            entry_binds: vec![
                TlvEntryFlagBind {
                    input: "after_marker".to_string(),
                    previous_entry_id: 4,
                    previous_entry_id_text: "0x4".to_string(),
                    line: None,
                },
                TlvEntryFlagBind {
                    input: "after_pad".to_string(),
                    previous_entry_id: 7,
                    previous_entry_id_text: String::new(),
                    line: None,
                },
            ],
            admission: None,
        },
        endian: Some(Endian::Little),
        max_size: Some(64),
        // A bound a limit names is written `name=N` in its own place, as its
        // attribute writes it: the chain's depth in the size words, the
        // field's size on its own line.
        max_size_limit: Some("payload_max".to_string()),
        max_size_at_build: false,
        max_count_limit: None,
        max_depth_limit: Some("depth".to_string()),
        // No `length-field`: the field a length is read from is part of a
        // length-ref's size, which this chain's size is not.
        // A flag states `value` or `fixed`, never both (docs/adr/0100 §3):
        // one of each, the fixed one in the author's hex spelling.
        flags: vec![
            FlagDef {
                name: "more".to_string(),
                bit: 7,
                width: 1,
                value: Some(1),
                value_text: "0x1".to_string(),
                fixed: None,
                fixed_text: String::new(),
                line: None,
            },
            FlagDef {
                name: "kind".to_string(),
                bit: 0,
                width: 5,
                value: None,
                value_text: String::new(),
                fixed: Some(0x1D),
                fixed_text: "0x1D".to_string(),
                line: None,
            },
        ],
        present_if: Some(PresentIfPredicate::Or(vec![
            PresentIfPredicate::literal(
                PresentIfAtom {
                    scope: PresentIfScope::Input,
                    field_id: "hdr".to_string(),
                    flag_name: "ext".to_string(),
                    entry_id: None,
                    entry_id_text: String::new(),
                },
                true,
            ),
            PresentIfPredicate::Atom(PresentIfAtom::local("hdr", "alt")),
            // The chain form, the author's hex spelling kept: the review
            // surface must show `0x2`, not the `2` the model computes with.
            PresentIfPredicate::literal(PresentIfAtom::chain("ext", 2, "0x2"), true),
        ])),
        feature: Some("wide-arm".to_string()),
        repeat_body_alias: Some("rb".to_string()),
        max_count: Some(9),
        tlv_chain_body_alias: Some("tb".to_string()),
        dma_burst_align: Some(16),
        embed_body_alias: Some("eb".to_string()),
        embed_length_from: Some("len".to_string()),
        length_arith: Some(-2),
        quantity: None,
        // The author's spelling of the one value the frame holds, kept.
        fixed: Some(0x2A),
        fixed_text: "0x2A".to_string(),
        // The values the frame may hold, in the author's spelling, and the
        // statement that a byte string holds a byte that is not zero
        // (docs/adr/0100 §6), each on a line of its own after `fixed`.
        range: Some(ValueRange {
            min: Some(1),
            max: None,
        }),
        range_text: "0x1..".to_string(),
        nonzero: true,
        capacity: None,
    };

    let m = CodecModel {
        name: "env".to_string(),
        default_endian: Endian::Big,
        input_length: Some(32),
        fields: vec![f],
        variant: Some(CodecVariant {
            tag_field: Some("hdr".to_string()),
            tag_flag: Some("mid".to_string()),
            tag_except: Vec::new(),
            arms: vec![VariantArm {
                value: 1,
                // The author's spelling, and deliberately a hex one:
                // this case is the whole-output comparison, so it is
                // where a renderer that went back to printing the
                // number would show up.
                value_text: "0x01".to_string(),
                body_alias: "one".to_string(),
                is_default: false,
                // A build feature, which is the whole-output case's to show:
                // it stands before the arrow (docs/adr/0072).
                feature: Some("one-wire".to_string()),
                crosses: false,
                line: None,
            }],
            default_arm: Some(VariantArm {
                value: 0,
                // Empty, as the parser leaves a catch-all: the fallback
                // prints the number, and this case pins that too.
                value_text: String::new(),
                body_alias: "zero".to_string(),
                is_default: true,
                // A catch-all a build without its feature crosses, which the
                // whole output shows after the feature (docs/adr/0072,
                // amendment of 2026-12-15).
                feature: Some("zero-wire".to_string()),
                crosses: true,
                line: None,
            }),
            refusals: Vec::new(),
            peek_byte: Some(PeekByteSpec {
                id: "pk".to_string(),
                flags: vec![FlagDef {
                    name: "k".to_string(),
                    bit: 0,
                    width: 2,
                    value: None,
                    value_text: String::new(),
                    fixed: None,
                    fixed_text: String::new(),
                    line: None,
                }],
            }),
        }),
        flag_inputs: vec![FlagInput {
            name: "hdr".to_string(),
            width: 8,
        }],
        test_vectors: vec![CodecTestVector {
            hex: vec![0xab],
            // The author's spelling, bare as every fixture writes it.
            hex_text: "ab".to_string(),
            decoded: DecodedValue::Plain {
                fields: vec![DecodedField {
                    name: "payload".to_string(),
                    value: DecodedFieldValue::Bytes(vec![0x01]),
                    // Empty, as the parser leaves a non-numeric value:
                    // a `Bytes` payload's spelling is its `hex=`
                    // attribute, not this companion's subject.
                    value_text: String::new(),
                }],
            },
            source_line: 7,
        }],
        source_location: None,
        encoding: Default::default(),
        cbor_entries: Vec::new(),
        content_line: None,
        encode_may_fail: false,
        frequency: Default::default(),
        source: Default::default(),
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    };

    let expected = "\
codec env endian big input-length 32
  flag-input hdr width 8
  field payload: bytes at byte 4 bit 2 size tlv-chain max-depth depth=3 \
terminate entry-flag more
    endian little
    max-size payload_max=64
    length-arith -2
    max-count 9
    repeat-body rb
    tlv-body tb
    entry-id ctl.kind
    entry-flag-bind after_marker previous-entry-id 0x4
    entry-flag-bind after_pad previous-entry-id 7
    embed-body eb
    embed-length-from len
    dma-align 16
    fixed 0x2A
    range 0x1..
    nonzero
    present-if not input:hdr.ext or local:hdr.alt or not chain:ext has 0x2
    feature wide-arm
    flag more bit 7 width 1 value 0x1
    flag kind bit 0 width 5 fixed 0x1D
  variant tag-field hdr tag-flag mid peek-byte pk
    peek-flag k bit 0 width 2
    arm 0x01 feature one-wire -> one
    default-arm 0 feature zero-wire crosses -> zero default
  test ab @line 7
    payload = bytes 0x01
";

    assert_eq!(render(&ForgeDocument::Codec(m)).unwrap(), expected);
}

/// An arm a build without its feature crosses reads back from its page with
/// the feature and the crossing, and one it refuses with the feature alone
/// (docs/adr/0072, amendment of 2026-12-15).
#[test]
fn a_crossed_arm_reads_back_with_its_feature_and_its_crossing() {
    let page = "codec env endian big
  variant tag-field pk tag-flag k peek-byte pk
    peek-flag k bit 0 width 2
    arm 0x01 feature one-wire -> one
    arm 0x02 feature two-wire crosses -> two default
    default-arm 0 feature rest-wire crosses -> one
";
    let doc = unpseudo::parse(page).expect("the page reads back");
    assert_eq!(render(&doc).expect("a codec renders"), page);
    let ForgeDocument::Codec(m) = doc else {
        panic!("a codec page reads back as a codec");
    };
    let v = m.variant.expect("the variant reads back");
    let read: Vec<(Option<&str>, bool)> = v
        .arms
        .iter()
        .chain(v.default_arm.iter())
        .map(|a| (a.feature.as_deref(), a.crosses))
        .collect();
    assert_eq!(
        read,
        [
            (Some("one-wire"), false),
            (Some("two-wire"), true),
            (Some("rest-wire"), true)
        ]
    );
}

/// The field a length-ref reads its length from is part of its size: a page
/// that names it reads back to a length-ref carrying it, and a page that
/// leaves the `length-field` line out is refused on the field's own line,
/// as the document's parser refuses the attribute left out.
#[test]
fn a_length_ref_reads_back_only_with_the_field_its_length_is_read_from() {
    let named = "codec env endian big
  field len: uint8 at byte 0 size fixed 8
  field payload: bytes at byte 1 size length-ref
    length-field len
";
    let ForgeDocument::Codec(m) = unpseudo::parse(named).expect("the page reads back") else {
        panic!("a codec page reads back as a codec");
    };
    match &m.fields[1].bit_size {
        BitSize::LengthRef { length_field } => assert_eq!(length_field, "len"),
        other => panic!("payload reads back as a length-ref, not {other:?}"),
    }
    assert_eq!(m.fields[1].length_field(), Some("len"));

    let unnamed = "codec env endian big
  field len: uint8 at byte 0 size fixed 8
  field payload: bytes at byte 1 size length-ref
";
    let refused = unpseudo::parse(unnamed).expect_err("a length-ref names its length field");
    assert_eq!(
        refused.line, 3,
        "the refusal names the field's line: {refused:?}"
    );
    assert!(
        refused.why.contains("length-field"),
        "the refusal names the clause left out: {refused:?}"
    );
}

/// A codec bound that names a limit is written `name=N` where its number
/// stands, as its attribute writes it, and reads back with the name beside the
/// number (docs/adr/0077 section 8): a field's `max-size`, a repeat's
/// `max-count`, a chain's depth in its size words, and each bound of a
/// content-line entry apart.
#[test]
fn a_codec_bound_reads_back_with_the_limit_it_names() {
    let reads_back = |page: &str| {
        let doc = unpseudo::parse(page).expect("the page reads back");
        assert_eq!(render(&doc).expect("a codec renders"), page);
        let ForgeDocument::Codec(m) = doc else {
            panic!("a codec page reads back as a codec");
        };
        m
    };

    let sized = reads_back(
        "codec env endian big
  field len: uint32 at byte 0 size fixed 32
  field payload: bytes at byte 4 size length-ref
    max-size frame=1024
    length-field len
",
    );
    assert_eq!(sized.fields[1].max_size, Some(1024));
    assert_eq!(sized.fields[1].max_size_limit.as_deref(), Some("frame"));

    let counted = reads_back(
        "codec env endian big
  field n: uint8 at byte 0 size fixed 8
  field items: bytes at byte 1 size repeat length-field n
    max-count items_max=8
    repeat-body elem
",
    );
    assert_eq!(counted.fields[1].max_count, Some(8));
    assert_eq!(
        counted.fields[1].max_count_limit.as_deref(),
        Some("items_max")
    );

    let chained = reads_back(
        "codec env endian big
  field ext: bytes at byte 1 size tlv-chain max-depth depth_max=4 \
terminate exhaust-or-depth
    tlv-body entry
",
    );
    assert!(
        matches!(
            chained.fields[0].bit_size,
            BitSize::TlvChain {
                max_depth: Some(4),
                ..
            }
        ),
        "the depth reads back as its number: {:?}",
        chained.fields[0].bit_size
    );
    assert_eq!(
        chained.fields[0].max_depth_limit.as_deref(),
        Some("depth_max")
    );

    let lines = reads_back(
        "codec card encoding content-line component VCARD
  entry cats: string property CATEGORIES max-size cat_max=32 repeated \
max-count lines_max=4 separator , max-values values_max=8
",
    );
    let entry = &lines.content_line.as_ref().expect("a component").entries[0];
    assert_eq!(
        (entry.max_size, entry.max_size_limit.as_deref()),
        (Some(32), Some("cat_max"))
    );
    assert_eq!(
        (entry.max_count, entry.max_count_limit.as_deref()),
        (Some(4), Some("lines_max"))
    );
    assert_eq!(
        (entry.max_values, entry.max_values_limit.as_deref()),
        (Some(8), Some("values_max"))
    );
}

/// A limit the build that compiles the tree fixes (docs/adr/0222) is a line of
/// its own after the codec's head, and reads back to the document's limit and
/// to the field it bounds marked as bounded at the build, as the parser marks
/// it. Red if the line is not rendered, or the mark is not made on reading it
/// back.
#[test]
fn a_build_limit_reads_back_and_marks_the_field_it_bounds() {
    let page = "codec env endian big
  build-limit payload_max
  field len: uint32 at byte 0 size fixed 32
  field payload: bytes at byte 4 size length-ref
    max-size payload_max=1024
    length-field len
";
    let doc = unpseudo::parse(page).expect("the page reads back");
    assert_eq!(render(&doc).expect("a codec renders"), page);
    let ForgeDocument::Codec(m) = doc else {
        panic!("a codec page reads back as a codec");
    };
    assert_eq!(m.build_limits, vec!["payload_max".to_string()]);
    assert!(m.fields[1].max_size_at_build);
    assert!(!m.fields[0].max_size_at_build);
    assert_eq!(m.fields[1].bound(&m.fields), None);
}

/// A chain identifier that leaves flags out of its field: the field on the
/// `entry-id` line, then one `entry-id-except` line per flag in the order the
/// author listed them. The other shape of identifier — a single flag — is the
/// whole-output case above, and carries no such line. The chain's admission
/// (docs/adr/0173 decision 5) follows the identifier it reads: its head on one
/// line, then one line per identity it knows, each whole, as the author wrote
/// it with the mandatory mark its entries bear, then its repeat, the field its
/// view keeps the entry in, its build feature and the codec its body is read
/// by where it names them, after the value the chain reserves and the place
/// its parts hold its entries by (docs/adr/0199); the document's admission
/// sets come first in the codec, each body a set reads by a codec of its own
/// under it.
#[test]
fn a_chain_identifier_that_leaves_flags_out_and_its_admission_render_one_line_each() {
    let chain = CodecField {
        id: "ext".to_string(),
        line: None,
        sce_type: SceType::Bytes,
        byte_offset: 1,
        bit_offset: None,
        bit_size: BitSize::TlvChain {
            max_depth: Some(4),
            terminate_on: TlvTerminateStrategy::EntryFlag {
                flag_name: "Z".to_string(),
            },
            entry_id: Some(TlvEntryId {
                carrier: None,
                name: "header".to_string(),
                except: vec!["Z".to_string(), "M".to_string()],
            }),
            entry_binds: Vec::new(),
            admission: Some(Box::new(TlvAdmission {
                mandatory_carrier: "header".to_string(),
                mandatory_flag: "M".to_string(),
                known: vec![
                    TlvKnown {
                        id: 1,
                        id_text: "0x1".to_string(),
                        repeat: TlvRepeat::Last,
                        keep: None,
                        feature: None,
                        body: None,
                        mandatory: false,
                        line: None,
                    },
                    TlvKnown {
                        id: 34,
                        id_text: String::new(),
                        repeat: TlvRepeat::Refuse,
                        keep: Some("session".to_string()),
                        feature: Some("transport-shm".to_string()),
                        body: Some("shm_body".to_string()),
                        mandatory: true,
                        line: None,
                    },
                ],
                reserved: Some(TlvReserved {
                    carrier: "header".to_string(),
                    flag: "enc".to_string(),
                    value: 3,
                    value_text: "0b11".to_string(),
                    refuse: true,
                }),
                place_by_identity: true,
                tail: None,
                line: None,
            })),
        },
        endian: None,
        max_size: None,
        max_size_limit: None,
        max_size_at_build: false,
        max_count_limit: None,
        max_depth_limit: None,
        flags: Vec::new(),
        present_if: None,
        feature: None,
        repeat_body_alias: None,
        max_count: None,
        tlv_chain_body_alias: Some("entry".to_string()),
        dma_burst_align: None,
        embed_body_alias: None,
        embed_length_from: None,
        length_arith: None,
        quantity: None,
        fixed: None,
        fixed_text: String::new(),
        range: None,
        range_text: String::new(),
        nonzero: false,
        capacity: None,
    };
    let m = CodecModel {
        name: "env".to_string(),
        default_endian: Endian::Big,
        input_length: None,
        fields: vec![chain],
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
        encoding: Default::default(),
        cbor_entries: Vec::new(),
        content_line: None,
        encode_may_fail: false,
        frequency: Default::default(),
        source: Default::default(),
        admission_sets: vec![AdmissionSetDecl {
            name: "strict".to_string(),
            refuse_unknown_mandatory: true,
            refuse_reserved: true,
            refuse_unread_body: true,
            bodies: vec![SetBodyDecl {
                chain: "ext".to_string(),
                id: 34,
                id_text: "0x22".to_string(),
                codec: "strict_shm_body".to_string(),
                line: None,
            }],
            line: None,
        }],
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    };
    assert_eq!(
        render(&ForgeDocument::Codec(m)).unwrap(),
        "\
codec env endian big
  admission-set strict unknown-mandatory refuse reserved refuse unread-body refuse
    body ext 0x22 codec strict_shm_body
  field ext: bytes at byte 1 size tlv-chain max-depth 4 \
terminate entry-flag Z
    tlv-body entry
    entry-id header
    entry-id-except header.Z
    entry-id-except header.M
    admit unknown-mandatory refuse mandatory-flag header.M
    admit-reserved header.enc value 0b11 refuse
    admit-place by-identity
    known 0x1 mandatory false repeat last
    known 34 mandatory true repeat refuse keep session feature transport-shm body shm_body
"
    );
}

/// The three MCU kinds, with every optional field populated.
///
/// The enum spellings asserted here are the grammar's
/// (`xs:enumeration`), not serde's: `raw_eth` and `acq_rel` are snake
/// while `signal-event` and `non-cacheable` are kebab, and rendering
/// either family by the Rust enum's `rename_all` would print a word no
/// author ever wrote.
#[test]
fn each_mcu_kind_renders_every_field_it_can_carry() {
    let wk = WorkerModel {
        name: "rx".to_string(),
        link_rx: "udp0".to_string(),
        inbox: InboxConfig {
            queue_ref: "rx_events".to_string(),
        },
        outbox: Some("tx0".to_string()),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Worker(wk)).unwrap(),
        "worker rx link-rx udp0 inbox rx_events outbox tx0\n"
    );

    let bp = BufferPoolModel {
        name: "pool".to_string(),
        slot_count: 8,
        slot_size: 256,
        section: "sram1".to_string(),
        alignment: 32,
        dma_channel: Some("ch3".to_string()),
        cache_policy: CachePolicy::NonCacheable,
        sharing: PoolSharing::Shared,
        variant: BufferPoolVariant::Reassembly(ReassemblyConfig {
            max_fragments_per_message: 4,
            reassembly_timeout_ms: 500,
            per_peer_quota: 2,
        }),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::BufferPool(bp)).unwrap(),
        "buffer-pool pool slots 8 size 256 section sram1 align 32 \
         cache non-cacheable dma ch3 sharing shared\n  \
         reassembly max-fragments 4 timeout 500ms per-peer-quota 2\n"
    );

    let lk = LinkModel {
        name: "eth".to_string(),
        class: LinkClass::RawEth,
        framer: "frame".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::SignalEvent,
        inbound: vec![LinkInboundEvent {
            event: "rx".to_string(),
            when: Some("len > 0".to_string()),
            when_spelling: None,
            decode: None,
            each: None,
            inputs: Vec::new(),
        }],
        outbound: vec![LinkOutboundEvent {
            event: "tx".to_string(),
            encode: "enc".to_string(),
        }],
        rx_pool: Some("rp".to_string()),
        tx_pool: Some("tp".to_string()),
        stage_pool: Some("sp".to_string()),
        accept_stage_copy_rate: true,
        tx: Default::default(),
        instances: Default::default(),
        source_location: None,
    };
    assert_eq!(
        render(&ForgeDocument::Link(lk)).unwrap(),
        "link eth class raw_eth framer frame backpressure signal-event \
         accept-stage-copy-rate\n  rx-pool rp\n  tx-pool tp\n  \
         stage-pool sp\n  inbound rx when len > 0\n  \
         outbound tx encode enc\n"
    );
}

/// An inbound row that decodes its body by a codec of its own, raises an event
/// per entry of a list of it and binds the codec's flag inputs from the
/// framer's frame (docs/adr/0111, D1) is on its page, each input a line after
/// the row, and reads back to the same model.
#[test]
fn an_inbound_row_renders_its_codec_its_list_and_its_inputs_and_reads_back() {
    let lk = ForgeDocument::Link(LinkModel {
        name: "session".to_string(),
        class: LinkClass::Tcp,
        framer: "header".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::Drop,
        inbound: vec![
            LinkInboundEvent {
                event: "peer.said".to_string(),
                when: Some("decoded.id === 2".to_string()),
                when_spelling: None,
                decode: Some("body".to_string()),
                each: Some("items".to_string()),
                inputs: vec![
                    LinkRowInput {
                        name: "wide".to_string(),
                        expr: "decoded.flags & 1".to_string(),
                        expr_spelling: None,
                    },
                    LinkRowInput {
                        name: "more".to_string(),
                        expr: "decoded.flags >> 1".to_string(),
                        expr_spelling: None,
                    },
                ],
            },
            LinkInboundEvent {
                event: "peer.any".to_string(),
                when: None,
                when_spelling: None,
                decode: None,
                each: None,
                inputs: Vec::new(),
            },
        ],
        outbound: vec![],
        rx_pool: None,
        tx_pool: None,
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: Default::default(),
        instances: Default::default(),
        source_location: None,
    });
    let page = render(&lk).unwrap();
    assert_eq!(
        page,
        "link session class tcp framer header backpressure drop
  \
         inbound peer.said decode body each items when decoded.id === 2
  \
         input wide decoded.flags & 1
  input more decoded.flags >> 1
  \
         inbound peer.any
"
    );
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&lk).expect("serializes"),
    );
}

/// A link's batching transmit side (docs/adr/0111, D3 and D4) is on its
/// page, a line each, and reads back to the same model.
#[test]
fn a_batching_link_renders_its_transmit_side_and_reads_back() {
    let lk = ForgeDocument::Link(LinkModel {
        name: "batched".to_string(),
        class: LinkClass::Tcp,
        framer: "frame".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::Drop,
        inbound: vec![],
        outbound: vec![LinkOutboundEvent {
            event: "send".to_string(),
            encode: "enc".to_string(),
        }],
        rx_pool: None,
        tx_pool: Some("tp".to_string()),
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: LinkTransmit {
            stages: Some(2),
            headroom: 4,
            tx_room: Some("link.room".to_string()),
            tx_idle: Some("link.idle".to_string()),
        },
        instances: LinkInstances {
            capacity: Some(2),
            opened: Some("link.opened".to_string()),
            closed: Some("link.closed".to_string()),
            refused: None,
            backpressure_event: None,
            listeners: Vec::new(),
        },
        source_location: None,
    });
    let page = render(&lk).unwrap();
    assert_eq!(
        page,
        "link batched class tcp framer frame backpressure drop\n  \
         tx-pool tp\n  headroom 4\n  stages 2\n  tx-room link.room\n  \
         tx-idle link.idle\n  instances 2\n  opened link.opened\n  \
         closed link.closed\n  outbound send encode enc\n"
    );
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&lk).expect("serializes"),
    );
}

/// The event a link's refusals are posted as (docs/adr/0111, D2) is on its
/// page, a line after its table's, and reads back to the same model.
#[test]
fn a_link_renders_the_event_its_refusals_are_posted_as_and_reads_back() {
    let lk = ForgeDocument::Link(LinkModel {
        name: "heard".to_string(),
        class: LinkClass::Tcp,
        framer: "frame".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::Drop,
        inbound: vec![LinkInboundEvent {
            event: "heard.frame".to_string(),
            when: None,
            when_spelling: None,
            decode: None,
            each: None,
            inputs: Vec::new(),
        }],
        outbound: vec![],
        rx_pool: None,
        tx_pool: None,
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: Default::default(),
        instances: LinkInstances {
            capacity: Some(1),
            opened: None,
            closed: None,
            refused: Some("heard.refused".to_string()),
            backpressure_event: None,
            listeners: Vec::new(),
        },
        source_location: None,
    });
    let page = render(&lk).unwrap();
    assert_eq!(
        page,
        "link heard class tcp framer frame backpressure drop\n  \
         instances 1\n  refused heard.refused\n  inbound heard.frame\n"
    );
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&lk).expect("serializes"),
    );
}

/// The event the policy `signal-event` posts (docs/adr/0111, D2, as amended
/// 2026-12-08) is on its link's page, a line after its table's, and reads back
/// to the same model. Red if the page drops the event, or the reader does.
#[test]
fn a_link_renders_the_event_it_signals_by_and_reads_back() {
    let lk = ForgeDocument::Link(LinkModel {
        name: "heard".to_string(),
        class: LinkClass::Tcp,
        framer: "frame".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::SignalEvent,
        inbound: vec![LinkInboundEvent {
            event: "heard.frame".to_string(),
            when: None,
            when_spelling: None,
            decode: None,
            each: None,
            inputs: Vec::new(),
        }],
        outbound: vec![],
        rx_pool: None,
        tx_pool: None,
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: Default::default(),
        instances: LinkInstances {
            capacity: Some(1),
            opened: None,
            closed: None,
            refused: None,
            backpressure_event: Some("heard.lost".to_string()),
            listeners: Vec::new(),
        },
        source_location: None,
    });
    let page = render(&lk).unwrap();
    assert_eq!(
        page,
        "link heard class tcp framer frame backpressure signal-event\n  \
         instances 1\n  backpressure-event heard.lost\n  inbound heard.frame\n"
    );
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&lk).expect("serializes"),
    );
}

/// The listeners a link names (docs/adr/0111, D1, as amended 2026-12-08) are
/// on its page, a line each after the event its host's open posts, in the
/// order the link declares them, which is the order of the enum a listener is
/// a value of; and the page reads back to the same model. Red if the page
/// drops a listener or the reader does, or either changes their order.
#[test]
fn a_link_renders_the_listeners_it_names_and_reads_back() {
    let lk = ForgeDocument::Link(LinkModel {
        name: "served".to_string(),
        class: LinkClass::Tcp,
        framer: "frame".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::Drop,
        inbound: vec![],
        outbound: vec![],
        rx_pool: None,
        tx_pool: None,
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: Default::default(),
        instances: LinkInstances {
            capacity: Some(4),
            opened: Some("served.opened".to_string()),
            closed: None,
            refused: None,
            backpressure_event: None,
            listeners: vec!["secure".to_string(), "plain".to_string()],
        },
        source_location: None,
    });
    let page = render(&lk).unwrap();
    assert_eq!(
        page,
        "link served class tcp framer frame backpressure drop\n  \
         instances 4\n  opened served.opened\n  listener secure\n  \
         listener plain\n"
    );
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&lk).expect("serializes"),
    );
    match back {
        ForgeDocument::Link(read) => assert_eq!(read.instances.listeners, ["secure", "plain"]),
        other => panic!("the page reads back as a link: {:?}", other.kind()),
    }
}

/// A send over a link (docs/adr/0111, D3) is on its machine's page as the
/// `<send>` it is written as, of the link's type, and reads back as the
/// statement it is. Red if the renderer has no arm for the statement, which
/// then leaves the page, or if the reader leaves a send of the link's type a
/// `send`.
#[test]
fn a_send_over_a_link_renders_as_its_send_and_reads_back_as_the_statement() {
    use sce_build::forge::link_send::{ACTION_TYPE, SEND_TYPE};
    use sce_build::model::{Action, Param, SCXMLModel, State};

    let send = Action {
        action_type: ACTION_TYPE.to_string(),
        send_type: SEND_TYPE.to_string(),
        event: "spoken.query.send".to_string(),
        targetexpr: "peer".to_string(),
        id: "ask".to_string(),
        params: vec![Param {
            name: "query_id".to_string(),
            expr: "7".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut state = State {
        id: "s0".to_string(),
        ..Default::default()
    };
    state.on_entry_blocks = vec![vec![send]];
    let mut m = SCXMLModel {
        name: "m".to_string(),
        initial: "s0".to_string(),
        ..Default::default()
    };
    m.states.insert("s0".to_string(), state);

    let page = render(&ForgeDocument::Statechart(Box::new(m))).unwrap();
    assert!(
        page.contains(
            "    on entry:\n      send spoken.query.send:\n        to-expr peer\n        \
             type sce:link\n        id ask\n        param query_id = 7\n"
        ),
        "the statement is on the page as the send it is written as; got:\n{page}"
    );
    let back = match unpseudo::parse(&page) {
        Ok(ForgeDocument::Statechart(back)) => back,
        Ok(_) => panic!("the page reads back as a statechart"),
        Err(refused) => panic!("line {}: {}", refused.line, refused.why),
    };
    let read = &back.states["s0"].on_entry_blocks[0][0];
    assert_eq!(read.action_type, ACTION_TYPE);
    assert_eq!(
        (
            read.send_type.as_str(),
            read.event.as_str(),
            read.targetexpr.as_str(),
            read.id.as_str()
        ),
        (SEND_TYPE, "spoken.query.send", "peer", "ask")
    );
    assert_eq!(read.params.len(), 1);
    assert_eq!(
        (read.params[0].name.as_str(), read.params[0].expr.as_str()),
        ("query_id", "7")
    );
}

/// A reply names the request it answers (docs/adr/0240, D1) on its machine's
/// page, and reads back with it. Red if the renderer drops `sce:answers`, which
/// leaves the page a reply to the event being processed, or if the reader has no
/// clause for it.
#[test]
fn a_reply_renders_the_request_it_answers_and_reads_back_with_it() {
    use sce_build::model::{Action, SCXMLModel, State};

    let mut state = State {
        id: "s0".to_string(),
        ..Default::default()
    };
    state.on_entry_blocks = vec![vec![Action {
        action_type: "send".to_string(),
        event: "service.response.take".to_string(),
        target: "#client".to_string(),
        answers: "asked".to_string(),
        ..Default::default()
    }]];
    let mut m = SCXMLModel {
        name: "m".to_string(),
        initial: "s0".to_string(),
        ..Default::default()
    };
    m.states.insert("s0".to_string(), state);

    let page = render(&ForgeDocument::Statechart(Box::new(m))).unwrap();
    assert!(
        page.contains("        answers asked\n"),
        "the request is a clause of the send; got:\n{page}"
    );
    let back = match unpseudo::parse(&page) {
        Ok(ForgeDocument::Statechart(back)) => back,
        Ok(_) => panic!("the page reads back as a statechart"),
        Err(refused) => panic!("line {}: {}", refused.line, refused.why),
    };
    assert_eq!(back.states["s0"].on_entry_blocks[0][0].answers, "asked");
}

/// The thing an observation is of and the version it says of it
/// (docs/adr/0238, step 8) are clauses of the send's page, and read back with
/// it. Red if the renderer drops `sce:origin` or `sce:version`, which leaves the
/// page a fact of the machine's own journal, or if the reader has no clause for
/// one.
#[test]
fn an_observation_renders_what_it_is_of_and_reads_back_with_it() {
    use sce_build::model::{Action, SCXMLModel, State};

    let mut state = State {
        id: "s0".to_string(),
        ..Default::default()
    };
    state.on_entry_blocks = vec![vec![Action {
        action_type: "send".to_string(),
        event: "account.changed".to_string(),
        send_type: "sce:journal".to_string(),
        observed_origin: "account".to_string(),
        observed_version: "version".to_string(),
        ..Default::default()
    }]];
    let mut m = SCXMLModel {
        name: "m".to_string(),
        initial: "s0".to_string(),
        ..Default::default()
    };
    m.states.insert("s0".to_string(), state);

    let page = render(&ForgeDocument::Statechart(Box::new(m))).unwrap();
    assert!(
        page.contains("        origin account\n        version version\n"),
        "the two are clauses of the send; got:\n{page}"
    );
    let back = match unpseudo::parse(&page) {
        Ok(ForgeDocument::Statechart(back)) => back,
        Ok(_) => panic!("the page reads back as a statechart"),
        Err(refused) => panic!("line {}: {}", refused.line, refused.why),
    };
    let send = &back.states["s0"].on_entry_blocks[0][0];
    assert_eq!(
        (
            send.observed_origin.as_str(),
            send.observed_version.as_str()
        ),
        ("account", "version")
    );
}

/// A page states the bound of every loop and of every parameter of a type with
/// a length, as the document does (docs/adr/0169, D2): a page that states them
/// reads back with each, and one that leaves either out is refused on its line,
/// as the document's reader refuses the document. Turns red if
/// `unpseudo::parse_stmt` reads a `while` with no `max`, or
/// `unpseudo::parse_algorithm` a `bytes` parameter with no bracket.
#[test]
fn a_page_that_leaves_a_loops_or_a_parameters_bound_out_is_refused() {
    let bounded = "\
algorithm probe(data: bytes[16], n: uint8) -> uint8
  var i: uint8 = 0
  while max 8 i < n:
    i = i + 1
  return i
";
    let ForgeDocument::Algorithm(m) = unpseudo::parse(bounded).expect("the page reads back") else {
        panic!("an algorithm page reads back as an algorithm");
    };
    assert_eq!(
        m.signature.params[0].bound.as_ref().map(|bound| bound.max),
        Some(16)
    );
    let Some(AlgorithmStmt::While { max_iter, .. }) = m.body.get(1) else {
        panic!("the loop is the body's second statement: {:?}", m.body);
    };
    assert_eq!(max_iter.max(), 8);

    let unbounded_loop = bounded.replace("while max 8 i < n:", "while i < n:");
    let refused = unpseudo::parse(&unbounded_loop).expect_err("a loop states its bound");
    assert_eq!(
        refused.line, 3,
        "the refusal names the loop's line: {refused:?}"
    );
    assert!(
        refused.why.contains("the most passes it makes"),
        "the refusal names what the loop leaves out: {refused:?}"
    );

    let unbounded_param = bounded.replace("data: bytes[16]", "data: bytes");
    let refused = unpseudo::parse(&unbounded_param).expect_err("a parameter states its bound");
    assert_eq!(
        refused.line, 1,
        "the refusal names the head's line: {refused:?}"
    );
    assert!(
        refused.why.contains("`data: bytes` states no bound"),
        "the refusal names the parameter: {refused:?}"
    );
}
