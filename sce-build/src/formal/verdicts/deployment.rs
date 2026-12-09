//! The judge of a deployment's properties (docs/adr/0214, D6 to D8): each
//! guarantee over the product of the deployment's machines, searched by the
//! pinned TLC up to the counts the explorations name. A guarantee is judged
//! as it is of one machine: an `<sce:always>` and an `<sce:step>` as an
//! invariant of the product, an `<sce:recurs>` and an `<sce:leads-to>` as a
//! property of the product with what its progress is judged with, which the
//! judgement names, and an `<sce:possible>` as `AG EF` over the product's
//! graph.
//!
//! What a run that holds is said to show is read as it is of one machine: a
//! run for each count the search may reach (the most events that arrive at
//! each member, the most a wire holds, the most entries a journal a member
//! follows holds) says whether it was reached, the sets of values each
//! member's exploration names are bounds every run is within, and TLC's
//! integers are one more where a member's step can be withheld at them. A
//! guarantee that holds is then judged again with each of its parts made
//! stronger, and is vacuous where it still holds.
//!
//! A violation is said with TLC's account of the run and no scenario: a
//! scenario is the run of one machine every lane replays, and a run of a
//! product is of several. Before the account the run is placed in the
//! documents (docs/adr/0214, the amendment of 2026-12-09): each step of a
//! member at the lines of the transitions it took, and each step of a link a
//! member imports at the line of its import. A possibility that holds has
//! no witness written for the same reason. That every macrostep of a member
//! ends is that member's own judgement alone.

use std::path::Path;

use super::together::{self, Outcome, Planned};
use super::{
    beyond_tlc, broken_head, classify, decide_possibles, guarantee_checks, overflowed,
    possible_verdict, push, roots_over, show_violation, stage_module, stage_modules, unanswered,
    unheld, vacuous, vacuous_by, verdict_of, within_bound, within_integer_range, within_named,
    GuaranteeChecks, PropertyVerdict, Verdict,
};
use crate::formal::models::{
    possible_over_each, read_roots, semantics_extend_apalache, Parsed, Report,
};
use crate::formal::properties::deployment::{self as product, Documents, Product};
use crate::formal::properties::{
    Check, Guarantee, Judged, HAND_OFF_BOUND, WITHIN_HAND_OFFS, WITHIN_INTEGER_RANGE,
};
use crate::formal::{tlc, toolchain, FormalError, WorkDir};

/// A judgement of a deployment's properties: each guarantee's verdict, in
/// document order, and what its progress guarantees were judged with, each
/// named ([`Product::fair`]), where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgement {
    pub verdicts: Vec<PropertyVerdict>,
    pub fair: Vec<String>,
}

/// What the line that names what progress was judged with begins with.
const PROGRESS_LINE: &str = "progress is judged with";

impl Judgement {
    /// Why the judgement is not that every property holds, as the diagnostic
    /// the judge leaves through, or `None` where each holds: as of one
    /// machine, a violation or a property not judged is `formal/verdict`,
    /// and, where there is none, a vacuous property is
    /// `formal/property-refused`. `document` names the properties document.
    pub fn failure(&self, document: &str) -> Option<FormalError> {
        let failures = unheld(&self.verdicts);
        if !failures.is_empty() {
            return Some(FormalError::Verdict {
                manifest: document.to_string(),
                runs: self.verdicts.len(),
                failures,
            });
        }
        let refused = vacuous(&self.verdicts);
        (!refused.is_empty()).then(|| FormalError::PropertyRefused {
            document: document.to_string(),
            refusals: refused,
        })
    }
}

/// Judge every guarantee of `documents`, the properties of a deployment,
/// over the product of its members with the pinned TLC, `resources` the
/// processors and memory each run is given, and write what each is said to
/// be. Every check of the product's state graph is made by as few runs as
/// TLC's answers allow, as of one machine (docs/adr/0115, D15, "One search
/// for many checks").
pub fn judge(
    documents: &Documents,
    resources: tlc::Resources,
    report_to: &mut Report<'_>,
) -> Result<Judgement, FormalError> {
    let written = product::write(documents)?;
    for member in &written.members {
        if let Some(refused) = beyond_tlc(&written.module, &member.written.machine) {
            return Err(refused);
        }
    }
    // Each member's model reads Appendix D, whose values are the pinned
    // Apalache's (docs/adr/0156, D17), so TLC is given its standard modules.
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())?;
    let stage = WorkDir::new("properties")?;
    stage_product(stage.path(), &written)?;
    let runner = Runner {
        tools: admitted.tools(),
        sources: stage.path(),
        product: &written,
        resources,
    };

    let guarantees: Vec<&Guarantee> = written.guarantees.iter().collect();
    let decided = decide_possibles(&guarantees, true, |predicates| runner.decide(predicates))?;
    let mut plan = Vec::new();
    let counted: Vec<usize> = written
        .counted
        .iter()
        .map(|counted| push(&mut plan, Planned::invariant(&counted.invariant)))
        .collect();
    let integer_range = written
        .cuts
        .then(|| push(&mut plan, Planned::invariant(WITHIN_INTEGER_RANGE)));
    let hand_offs = written
        .children
        .then(|| push(&mut plan, Planned::invariant(WITHIN_HAND_OFFS)));
    let checks: Vec<GuaranteeChecks> = written
        .guarantees
        .iter()
        .map(|guarantee| guarantee_checks(&mut plan, guarantee, false))
        .collect();
    let found = runner.settle(&plan)?;
    let holding = runner.holding(&counted, integer_range, hand_offs, &found);
    // docs/adr/0214, D6: a progress guarantee holds of the behaviours that
    // are fair as named here and no others, so the judgement says so before
    // it says what holds.
    if !written.fair.is_empty() {
        (report_to.out)(&format!("{PROGRESS_LINE}: {}", written.fair.join("; ")));
    }
    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    for (at, guarantee) in written.guarantees.iter().enumerate() {
        let _step = crate::formal::progress::step(format!(
            "guarantee {} of {}, {}",
            at + 1,
            written.guarantees.len(),
            guarantee.req
        ));
        let planned = &checks[at];
        let what = format!("{} ({})", guarantee.operator, guarantee.req);
        let (verdict, head) = if let Some(place) = planned.own {
            (
                runner.said(&found[place], plan[place].checked, &holding),
                broken_head(&found[place], &what),
            )
        } else if let Some(decided) = &decided[at] {
            (possible_verdict(decided.possible.clone(), &holding), None)
        } else {
            let (verdict, run) = runner.alone(guarantee.judged, &guarantee.operator, &holding)?;
            (
                verdict,
                run.map(|run| crate::formal::progress::violation_head(run, &what)),
            )
        };
        let mut verdict = vacuous_by(
            verdict,
            &guarantee.strengthened,
            |part, stronger| -> Result<bool, FormalError> {
                Ok(match guarantee.judged {
                    Judged::Invariant => found[planned.stronger[part]].holds(),
                    Judged::Possible => decided[at]
                        .as_ref()
                        .is_some_and(|decided| matches!(decided.stronger[part], Ok(true))),
                    Judged::Temporal | Judged::Refinement => runner
                        .alone(guarantee.judged, &stronger.operator, &holding)?
                        .0
                        .holds(),
                })
            },
        )?;
        if let Verdict::Violated { run, .. } = &mut verdict {
            *run = format!("{}\n{run}", written.legend());
        }
        let judged = PropertyVerdict {
            req: guarantee.req.clone(),
            form: guarantee.form.to_string(),
            verdict,
            witness: None,
        };
        (report_to.out)(&judged.to_string());
        show_violation(report_to, &judged.verdict, head.as_deref());
        verdicts.push(judged);
    }
    Ok(Judgement {
        verdicts,
        fair: written.fair,
    })
}

/// Read every module a judgement of `documents`, the properties of a
/// deployment, reads with SANY alone, and make no run: the modules [`judge`]
/// writes and stages ([`stage_product`]), each root a run of the product
/// names ([`roots_over`]) read in a process of its own, judged from SANY's
/// report; refused as [`judge`] refuses where a member's model writes a
/// literal TLC cannot hold.
pub fn parse(
    documents: &Documents,
    resources: tlc::Resources,
    report_to: &mut Report<'_>,
) -> Result<Parsed, FormalError> {
    let written = product::write(documents)?;
    for member in &written.members {
        if let Some(refused) = beyond_tlc(&written.module, &member.written.machine) {
            return Err(refused);
        }
    }
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())?;
    let stage = WorkDir::new("properties")?;
    stage_product(stage.path(), &written)?;
    let guarantees: Vec<&Guarantee> = written.guarantees.iter().collect();
    let roots = roots_over(
        stage.path(),
        &written.module,
        &guarantees,
        |predicates| written.possibles_module(predicates),
        "",
    );
    read_roots(admitted.tools(), &roots, resources, report_to)
}

/// Write the modules of the product `written` into `dir`, where every run of
/// it reads them: each member's ([`stage_modules`]), the product module,
/// and what a journal, a causal group or a link it names promises.
fn stage_product(dir: &Path, written: &Product) -> Result<(), FormalError> {
    for member in &written.members {
        stage_modules(dir, &member.written)?;
    }
    stage_module(dir, &written.module, &written.text)?;
    // docs/adr/0214, D5, D6 and the amendment of 2026-12-09: a journal a
    // member follows is an instance of what a reader of one may rely on, a
    // causal group a member reads one of what a member of one may rely on,
    // and a link a member imports one of what its host promises, each staged
    // beside the product that names it.
    for (module, text) in written.promised() {
        stage_module(dir, module, text)?;
    }
    Ok(())
}

/// The runs of one judgement of a product, over the modules staged once.
struct Runner<'a> {
    tools: tlc::Tools<'a>,
    sources: &'a Path,
    product: &'a Product,
    resources: tlc::Resources,
}

impl Runner<'_> {
    /// One run of the product checking `check`, refused where it gave a
    /// queue of a member more than its capacity ([`overflowed`]).
    fn run(&self, check: Check<'_>) -> Result<tlc::Answer, FormalError> {
        let module = &self.product.module;
        let config_name = format!("{module}.cfg");
        let answer = tlc::run(&tlc::Run {
            tools: self.tools,
            sources: self.sources,
            module,
            config_name: &config_name,
            config_text: &self.product.config(check),
            extra: &[],
            resources: self.resources,
            write_graph: false,
        })?;
        match overflowed(module, &answer) {
            Some(refused) => Err(refused),
            None => Ok(answer),
        }
    }

    /// Every check of `plan` made by as few runs of the product as TLC's
    /// answers allow ([`together::settle`]).
    fn settle(&self, plan: &[Planned<'_>]) -> Result<Vec<Outcome>, FormalError> {
        together::settle(plan, |checks| {
            let (invariants, properties) = together::listed(checks);
            let _step = crate::formal::progress::step(together::step_of(checks));
            self.run(Check::Together {
                invariants: &invariants,
                properties: &properties,
            })
        })
    }

    /// What a run that holds is said to show, `found` what the runs answered
    /// of the checks `counted` (one for each count the search may reach, in
    /// the product's order), `integer_range` and `hand_offs` are in its
    /// plan: the whole space, or within the counts the search reached, the
    /// bounds every run is within, TLC's integers where a step was withheld at
    /// them, and a hand-off to a child withheld (docs/adr/0214, the amendment
    /// of 2026-12-09, S25); or nothing where a run did not answer.
    fn holding(
        &self,
        counted: &[usize],
        integer_range: Option<usize>,
        hand_offs: Option<usize>,
        found: &[Outcome],
    ) -> Verdict {
        let mut reached = Vec::new();
        let mut unanswered_at = None;
        for (count, &at) in self.product.counted.iter().zip(counted) {
            match &found[at] {
                Outcome::Holds => {}
                Outcome::Broken(_) => reached.push(count.bound.clone()),
                other => {
                    if unanswered_at.is_none() {
                        unanswered_at = Some(Verdict::NotJudged {
                            why: unanswered(
                                other,
                                &format!("whether the search reached {}", count.bound),
                            ),
                        });
                    }
                }
            }
        }
        let holding = match unanswered_at {
            Some(not_judged) => not_judged,
            None if reached.is_empty() => Verdict::HoldsOfTheWholeSpace,
            None => Verdict::HoldsWithin { bounds: reached },
        };
        let range = match integer_range.map(|at| &found[at]) {
            None | Some(Outcome::Holds) => Ok(false),
            Some(Outcome::Broken(_)) => Ok(true),
            Some(other) => Err(unanswered(
                other,
                "whether a step was withheld at TLC's integers",
            )),
        };
        let handed = match hand_offs.map(|at| &found[at]) {
            None | Some(Outcome::Holds) => Ok(false),
            Some(Outcome::Broken(_)) => Ok(true),
            Some(other) => Err(unanswered(
                other,
                "whether a hand-off to a child was withheld",
            )),
        };
        within_bound(
            within_integer_range(within_named(holding, &self.product.named), range),
            handed,
            HAND_OFF_BOUND,
        )
    }

    /// `verdict`, with the run of a violation placed in the documents it is of
    /// (docs/adr/0214, the amendment of 2026-12-09) before TLC's account of
    /// it, which `output` holds: each step of a member at the lines of the
    /// transitions it took, each step of a link at its import
    /// ([`Product::placed`]). A run that cannot be placed says why, and keeps
    /// TLC's account.
    fn placed(&self, mut verdict: Verdict, output: &str) -> Verdict {
        if let Verdict::Violated { run, .. } = &mut verdict {
            let said = match self.product.placed(output) {
                Ok(steps) => product::in_documents(&steps),
                Err(why) => format!("the run is not placed in the documents: {why}"),
            };
            *run = format!("{said}\n{run}");
        }
        verdict
    }

    /// What `found` says of `checked` ([`verdict_of`]), with the run of a
    /// violation placed in the documents it is of ([`Runner::placed`]);
    /// `holding` is what a run that holds is said to show.
    fn said(&self, found: &Outcome, checked: together::Checked<'_>, holding: &Verdict) -> Verdict {
        let verdict = verdict_of(found, checked, holding);
        match found {
            Outcome::Broken(answer) => self.placed(verdict, &answer.output),
            Outcome::Holds | Outcome::Unanswered(_) | Outcome::Unasked => verdict,
        }
    }

    /// `AG EF` of each of `predicates`, decided over the one graph of the
    /// product whose states carry them all, in order; or why the graph was
    /// not read.
    fn decide(&self, predicates: &[&str]) -> Result<Result<Vec<bool>, String>, FormalError> {
        let (name, text) = self.product.possibles_module(predicates);
        let _step = crate::formal::progress::step(together::step_of_names(predicates));
        possible_over_each(
            self.tools,
            self.sources,
            (name.as_str(), text.as_str()),
            &self.product.config(Check::Nothing),
            self.resources,
            predicates.len(),
        )
    }

    /// What a run of its own says of `operator`, judged as `judged`, and the
    /// number of the run that found the violation it says, where it says
    /// one; `holding` is what a run that holds is said to show. An invariant
    /// is a run of the product's specification, a progress guarantee one of
    /// the specification with what progress is judged with, and a
    /// possibility `AG EF` over the graph of the product whose states carry
    /// it, where a violation is said only of a space explored whole.
    fn alone(
        &self,
        judged: Judged,
        operator: &str,
        holding: &Verdict,
    ) -> Result<(Verdict, Option<usize>), FormalError> {
        let (answer, violated) = match judged {
            Judged::Invariant => (self.run(Check::Invariant(operator))?, tlc::SAFETY),
            Judged::Temporal => (self.run(Check::Property(operator))?, tlc::LIVENESS),
            Judged::Possible => {
                let decided = self.decide(&[operator])?.map(|each| each[0]);
                return Ok((possible_verdict(decided, holding), None));
            }
            // The properties of a deployment hold no refinement: one is of
            // one machine, and is refused where the product is written.
            Judged::Refinement => {
                return Ok((
                    Verdict::NotJudged {
                        why: "a refinement is of one machine, and is judged of no product"
                            .to_string(),
                    },
                    None,
                ))
            }
        };
        let verdict = self.placed(classify(&answer, violated, holding), &answer.output);
        let run = matches!(verdict, Verdict::Violated { .. }).then_some(answer.run);
        Ok((verdict, run))
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::path::PathBuf;

    use super::*;
    use crate::formal::properties::{read_subject, Subject};

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The lines of listen_server.scxml: the import of its link, and the
    /// transitions that take the open, the close and a note after the close.
    const IMPORT: u32 = 9;
    const OPENED: u32 = 11;
    const CLOSED: u32 = 15;
    const STALE: u32 = 18;

    /// docs/adr/0214, the amendment of 2026-12-09: the run TLC finds of the
    /// product of a member and the link it imports, without the engine's
    /// promise that a frame of an instance no longer held is discarded, comes
    /// back as the lines of the documents: each step of the member at the
    /// transition it took, the open, then the close, then the note after the
    /// close, and each step of the link at its import, a frame handed on
    /// after the close among them. Turns red if a step of the member is
    /// placed at another line, a step of the link at another than its
    /// import, the frame after the close is said discarded, or the product
    /// breaks LISTEN-1 otherwise than by that frame.
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn the_run_without_discarding_stale_frames_comes_back_as_document_lines() {
        let documents = match read_subject(
            &fixture("listen_properties.scxml"),
            &fixture("listen_exploration.scxml"),
            crate::formal::document_model::Reading::default(),
        ) {
            Ok(Subject::Deployment(documents)) => *documents,
            Ok(Subject::Machine(_)) => panic!("the documents of a deployment"),
            Err(refused) => panic!("the documents are read: {refused:?}"),
        };
        let written = product::write(&documents).expect("a product");
        let text = std::fs::read_to_string(fixture("listen_server.scxml")).expect("the fixture");
        let lines: Vec<&str> = text.lines().collect();
        for (line, holds) in [
            (IMPORT, r#"kind="link""#),
            (OPENED, r#"event="peer.opened""#),
            (CLOSED, r#"event="peer.closed""#),
            (STALE, r#"target="stale""#),
        ] {
            let at = lines[line as usize - 1];
            assert!(at.contains(holds), "line {line}: {at}");
        }
        let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())
            .expect("the pinned TLC is installed");
        let stage = WorkDir::new("properties").expect("a working directory");
        for member in &written.members {
            stage_modules(stage.path(), &member.written).expect("staged");
        }
        stage_module(stage.path(), &written.module, &written.text).expect("staged");
        for (module, text) in written.promised() {
            stage_module(stage.path(), module, text).expect("staged");
        }
        let operator = &written.guarantees[0].operator;
        let promised = written.config(Check::Invariant(operator));
        assert!(promised.contains("    DiscardStale = TRUE\n"), "{promised}");
        let withheld = promised.replace("    DiscardStale = TRUE\n", "    DiscardStale = FALSE\n");
        let module = &written.module;
        let config_name = format!("{module}.cfg");
        let answer = tlc::run(&tlc::Run {
            tools: admitted.tools(),
            sources: stage.path(),
            module,
            config_name: &config_name,
            config_text: &withheld,
            extra: &[],
            resources: tlc::Resources {
                workers: NonZeroUsize::MIN,
                memory: tlc::Memory::of_total(4096),
            },
            write_graph: false,
        })
        .expect("TLC runs");
        assert_eq!(answer.status, tlc::SAFETY, "{}", answer.output);
        let placed = written.placed(&answer.output).expect("the run is placed");
        let said = product::in_documents(&placed);
        let of_member: Vec<u32> = placed
            .iter()
            .filter(|step| step.action == "Step1")
            .flat_map(|step| step.lines.iter().copied())
            .collect();
        assert_eq!(of_member, [OPENED, CLOSED, STALE], "{said}");
        let of_link: Vec<&str> = placed
            .iter()
            .filter(|step| step.action != "Step1")
            .map(|step| {
                assert_eq!(step.lines, [IMPORT], "{said}");
                step.action.as_str()
            })
            .collect();
        assert_eq!(of_link, ["Open1", "End1", "Hear1Row1"], "{said}");
        assert!(
            said.contains("the link `peer` hands on a frame as `peer.note` ("),
            "{said}"
        );
        assert!(
            placed
                .iter()
                .all(|step| step.member == "server"
                    && step.document.ends_with("listen_server.scxml")),
            "{said}"
        );
    }
}
