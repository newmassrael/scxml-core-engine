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
//! product is of several. A possibility that holds has no witness written
//! for the same reason. That every macrostep of a member ends is that
//! member's own judgement alone.

use std::path::Path;

use super::{
    beyond_tlc, classify, not_answered, overflowed, possible_verdict, stage_module, stage_modules,
    unheld, vacuous, within_integer_range, within_named, PropertyVerdict, Verdict,
};
use crate::formal::models::{possible_over, semantics_extend_apalache, Report};
use crate::formal::properties::deployment::{self as product, Documents, Product};
use crate::formal::properties::{Check, Judged, WITHIN_INTEGER_RANGE};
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
/// be.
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
    for member in &written.members {
        stage_modules(stage.path(), &member.written)?;
    }
    stage_module(stage.path(), &written.module, &written.text)?;
    // docs/adr/0214, D5 and the amendment of 2026-12-09: a journal a member
    // follows is an instance of what a reader of one may rely on, and a link a
    // member imports one of what its host promises, each staged beside the
    // product that names it.
    for (module, text) in written.promised() {
        stage_module(stage.path(), module, text)?;
    }
    let runner = Runner {
        tools: admitted.tools(),
        sources: stage.path(),
        product: &written,
        resources,
    };

    let holding = runner.holding()?;
    // docs/adr/0214, D6: a progress guarantee holds of the behaviours that
    // are fair as named here and no others, so the judgement says so before
    // it says what holds.
    if !written.fair.is_empty() {
        (report_to.out)(&format!("{PROGRESS_LINE}: {}", written.fair.join("; ")));
    }
    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    for guarantee in &written.guarantees {
        let mut verdict = runner.verdict(guarantee.judged, &guarantee.operator, &holding)?;
        if verdict.holds() {
            for stronger in &guarantee.strengthened {
                if runner
                    .verdict(guarantee.judged, &stronger.operator, &holding)?
                    .holds()
                {
                    verdict = Verdict::Vacuous {
                        part: stronger.part.clone(),
                        by: stronger.by,
                    };
                    break;
                }
            }
        }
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
        if let Verdict::Violated { run, .. } = &judged.verdict {
            (report_to.detail)(run);
        }
        verdicts.push(judged);
    }
    Ok(Judgement {
        verdicts,
        fair: written.fair,
    })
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

    /// What a run that holds is said to show: the whole space, or within the
    /// counts the search reached, each found by a run of its own, the bounds
    /// every run is within, and TLC's integers where a step was withheld at
    /// them; or nothing where a run did not answer.
    fn holding(&self) -> Result<Verdict, FormalError> {
        let mut reached = Vec::new();
        let mut unanswered = None;
        for counted in &self.product.counted {
            let answer = self.run(Check::Invariant(&counted.invariant))?;
            match answer.status {
                tlc::HOLDS => {}
                tlc::SAFETY => reached.push(counted.bound.clone()),
                status => {
                    if unanswered.is_none() {
                        unanswered = Some(Verdict::NotJudged {
                            why: not_answered(
                                &format!("whether the search reached {}", counted.bound),
                                status,
                                &answer.output,
                            ),
                        });
                    }
                }
            }
        }
        let holding = match unanswered {
            Some(not_judged) => not_judged,
            None if reached.is_empty() => Verdict::HoldsOfTheWholeSpace,
            None => Verdict::HoldsWithin { bounds: reached },
        };
        let range = self.integer_range()?;
        Ok(within_integer_range(
            within_named(holding, &self.product.named),
            range,
        ))
    }

    /// Whether the search withheld a step of a member because what it would
    /// compute leaves TLC's integers (docs/adr/0156, D17), as
    /// [`within_integer_range`] reads it.
    fn integer_range(&self) -> Result<Result<bool, String>, FormalError> {
        if !self.product.cuts {
            return Ok(Ok(false));
        }
        let answer = self.run(Check::Invariant(WITHIN_INTEGER_RANGE))?;
        Ok(match answer.status {
            tlc::HOLDS => Ok(false),
            tlc::SAFETY => Ok(true),
            status => Err(not_answered(
                "whether a step was withheld at TLC's integers",
                status,
                &answer.output,
            )),
        })
    }

    /// What the run that judges `operator` as `judged` says of it;
    /// `holding` is what a run that holds is said to show. An invariant is
    /// a run of the product's specification, a progress guarantee one of the
    /// specification with what progress is judged with, and a possibility
    /// `AG EF` over the graph of the product whose states carry it, where a
    /// violation is said only of a space explored whole.
    fn verdict(
        &self,
        judged: Judged,
        operator: &str,
        holding: &Verdict,
    ) -> Result<Verdict, FormalError> {
        Ok(match judged {
            Judged::Invariant => {
                let answer = self.run(Check::Invariant(operator))?;
                classify(&answer, tlc::SAFETY, holding)
            }
            Judged::Temporal => {
                let answer = self.run(Check::Property(operator))?;
                classify(&answer, tlc::LIVENESS, holding)
            }
            Judged::Possible => {
                let (name, text) = self.product.possible_module(operator);
                let possible = possible_over(
                    self.tools,
                    self.sources,
                    (name.as_str(), text.as_str()),
                    &[],
                    &self.product.config(Check::Nothing),
                    self.resources,
                )?;
                possible_verdict(possible, holding)
            }
            // The properties of a deployment hold no refinement: one is of
            // one machine, and is refused where the product is written.
            Judged::Refinement => Verdict::NotJudged {
                why: "a refinement is of one machine, and is judged of no product".to_string(),
            },
        })
    }
}
