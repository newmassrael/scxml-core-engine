//! The judge of a deployment's properties (docs/adr/0214, D6 to D8): each
//! guarantee as an invariant of the product of the deployment's machines,
//! searched by the pinned TLC up to the counts the explorations name.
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
//! product is of several. That every macrostep of a member ends is that
//! member's own judgement alone.

use std::path::Path;

use super::{
    beyond_tlc, classify, not_answered, overflowed, stage_module, stage_modules, unheld, vacuous,
    within_integer_range, within_named, PropertyVerdict, Verdict,
};
use crate::formal::models::{semantics_extend_apalache, Report};
use crate::formal::properties::deployment::{self as product, Documents, Product};
use crate::formal::properties::WITHIN_INTEGER_RANGE;
use crate::formal::{tlc, toolchain, FormalError, WorkDir};

/// A judgement of a deployment's properties: each guarantee's verdict, in
/// document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgement {
    pub verdicts: Vec<PropertyVerdict>,
}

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
    // docs/adr/0214, D5: a journal a member follows is an instance of what a
    // reader of one may rely on, staged beside the product that names it.
    if let Some((module, text)) = written.promised() {
        stage_module(stage.path(), module, text)?;
    }
    let runner = Runner {
        tools: admitted.tools(),
        sources: stage.path(),
        product: &written,
        resources,
    };

    let holding = runner.holding()?;
    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    for guarantee in &written.guarantees {
        let mut verdict = runner.verdict(&guarantee.operator, &holding)?;
        if verdict.holds() {
            for stronger in &guarantee.strengthened {
                if runner.verdict(&stronger.operator, &holding)?.holds() {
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
    Ok(Judgement { verdicts })
}

/// The runs of one judgement of a product, over the modules staged once.
struct Runner<'a> {
    tools: tlc::Tools<'a>,
    sources: &'a Path,
    product: &'a Product,
    resources: tlc::Resources,
}

impl Runner<'_> {
    /// One run of the product checking `invariant`, refused where it gave a
    /// queue of a member more than its capacity ([`overflowed`]).
    fn run(&self, invariant: &str) -> Result<tlc::Answer, FormalError> {
        let module = &self.product.module;
        let config_name = format!("{module}.cfg");
        let answer = tlc::run(&tlc::Run {
            tools: self.tools,
            sources: self.sources,
            module,
            config_name: &config_name,
            config_text: &self.product.config(invariant),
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
            let answer = self.run(&counted.invariant)?;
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
        let answer = self.run(WITHIN_INTEGER_RANGE)?;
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

    /// What the run that checks the invariant `operator` says of it;
    /// `holding` is what a run that holds is said to show.
    fn verdict(&self, operator: &str, holding: &Verdict) -> Result<Verdict, FormalError> {
        let answer = self.run(operator)?;
        Ok(classify(&answer, tlc::SAFETY, holding))
    }
}
