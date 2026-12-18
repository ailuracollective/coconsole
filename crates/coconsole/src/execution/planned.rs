//! Planned execution: prepare → authorize → apply or simulate.
//!
//! A planned command splits its work in two: domain code prepares an
//! immutable [`Plan`] without mutating domain state, and the runtime
//! alone decides what may happen to that plan under its authorization
//! policy — simulate it (dry-run), ask for confirmation, or apply it.
//! Handlers and domain code never decide dry-run, confirmation, or
//! force policy themselves; they supply the authorization inputs and
//! the plan, and [`planned_decision`] owns the gate.
//!
//! The gate order is fixed: a dry-run authorization simulates before
//! anything else is evaluated (simulation is read-only reporting of
//! the plan, so neither protection nor confirmation applies to it);
//! a protection error then blocks the plan before confirmation is
//! considered, and force never bypasses a protection; a plan that
//! requires confirmation and was not confirmed needs interaction —
//! non-interactively it fails closed with
//! [`confirmation_required`], interactively the caller asks through
//! its own confirmer and applies only on approval. Everything else
//! applies.
//!
//! This module decides; it does not invoke domain work, prompt, or
//! start a runtime. The synchronous pipeline that drives
//! prepare/simulate/apply closures through this gate is [`run_planned`].

use crate::core_contracts::error::{CommandError, CommandErrorKind};
use crate::machine_error::{CONFIRMATION_DECLINED_TEXT, CONFIRMATION_REQUIRED_TEXT};

/// Runtime-owned authorization inputs for one planned invocation.
///
/// Values, not policy: typically built from a handler's parsed flags;
/// the decision taken from them is always [`planned_decision`]'s.
///
/// Fields are named so call sites cannot transpose positional bools.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Authorization {
    dry_run: bool,
    confirmed: bool,
    force: bool,
    interactive: bool,
}

impl Authorization {
    /// Enables or disables dry-run simulation.
    pub const fn with_dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }

    /// Grants or withholds explicit confirmation.
    pub const fn with_confirmed(mut self, confirmed: bool) -> Self {
        self.confirmed = confirmed;
        self
    }

    /// Requests or withholds force.
    pub const fn with_force(mut self, force: bool) -> Self {
        self.force = force;
        self
    }

    /// Makes an interactive confirmer available or unavailable.
    pub const fn with_interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Simulation was requested (the conventional `--dry-run`): the
    /// plan is reported, never applied.
    pub const fn dry_run(&self) -> bool {
        self.dry_run
    }

    /// Explicit confirmation was already granted (the conventional
    /// `--yes`): a confirmation-requiring plan may apply without
    /// asking again.
    pub const fn confirmed(&self) -> bool {
        self.confirmed
    }

    /// Force was requested. This reaches apply unchanged for the
    /// domain's own conflict policy; it never bypasses a plan's
    /// protection error or the confirmation gate.
    pub const fn force(&self) -> bool {
        self.force
    }

    /// Interaction is available, so an unconfirmed plan that requires
    /// confirmation may be put to a confirmer instead of failing
    /// closed. The framework performs no terminal detection of its
    /// own: the caller that knows its channel supplies this input.
    pub const fn interactive(&self) -> bool {
        self.interactive
    }
}

/// An immutable prepared plan: the read-only result of preparation,
/// handed to simulation by reference and to apply by value.
///
/// Preparing a plan must not mutate domain state; anything a plan
/// describes happens only if apply runs. Plans are values held by
/// the caller between preparation and the runtime's decision, so a
/// plan can be inspected (simulated, confirmed against) without
/// being consumed, and only the decided apply path consumes it.
pub trait Plan {
    /// Whether applying this plan requires explicit confirmation
    /// when confirmation was not already granted.
    fn requires_confirmation(&self) -> bool {
        false
    }

    /// A hard protection rejection for this plan, when one applies.
    ///
    /// Protection is absolute: it blocks apply before confirmation
    /// is considered, and force never bypasses it. Simulation does
    /// not surface it — a dry run reports the plan as prepared.
    fn protection_error(&self) -> Option<ProtectionBlocked> {
        None
    }
}

/// A plan protection rejection carrying its domain message; the
/// runtime maps it to the typed `ProtectionBlocked` error kind.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProtectionBlocked {
    message: String,
}

impl ProtectionBlocked {
    /// Creates a protection rejection with the given message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The domain message describing why the plan is protected.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Converts into the typed command failure.
    pub fn into_error(self) -> CommandError {
        CommandError::protection_blocked(self.message)
    }
}

/// The runtime's decision for one prepared plan under one
/// [`Authorization`], made by [`planned_decision`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PlannedDecision {
    /// Report the plan without applying it (dry-run).
    Simulate,
    /// The plan requires confirmation that was not granted, and
    /// interaction is available: ask, then apply only on approval.
    ConfirmationRequired,
    /// Applies the plan.
    Apply,
}

/// Failure for a confirmation-requiring plan invoked without
/// confirmation in non-interactive mode: nothing was applied.
///
/// Typed and text-free; the runtime layer that presents the failure
/// owns the user-facing wording.
pub fn confirmation_required() -> CommandError {
    CommandError::confirmation_required()
}

/// Failure for a plan whose confirmation prompt was declined:
/// nothing was applied.
///
/// Typed and text-free; the runtime layer that presents the failure
/// owns the user-facing wording.
pub fn confirmation_declined() -> CommandError {
    CommandError::confirmation_declined()
}

/// Decides what may happen to `plan` under `authorization`.
///
/// Order: dry-run simulates first; then a protection error rejects
/// the plan (force never bypasses it); then an unconfirmed plan
/// that requires confirmation either needs interaction
/// ([`PlannedDecision::ConfirmationRequired`]) or, non-interactively,
/// fails with [`confirmation_required`]; everything else applies.
///
/// # Errors
///
/// Returns the plan's protection error unchanged, or
/// [`confirmation_required`] for an unconfirmed plan in
/// non-interactive mode.
pub fn planned_decision<P: Plan + ?Sized>(
    plan: &P,
    authorization: Authorization,
) -> Result<PlannedDecision, CommandError> {
    if authorization.dry_run() {
        return Ok(PlannedDecision::Simulate);
    }
    if let Some(error) = plan.protection_error() {
        return Err(error.into_error());
    }
    if plan.requires_confirmation() && !authorization.confirmed() {
        return if authorization.interactive() {
            Ok(PlannedDecision::ConfirmationRequired)
        } else {
            Err(confirmation_required())
        };
    }
    Ok(PlannedDecision::Apply)
}

/// The outcome of one planned execution: the same packaged shape
/// whether the plan was simulated or applied.
///
/// `T` is the apply output and `S` the simulation view of the plan.
/// A consumer that serializes outcomes serializes this one enum for
/// both paths; the framework itself renders neither side.
#[derive(Debug)]
pub enum PlannedOutcome<T, S> {
    /// Dry-run: the plan was prepared and simulated; apply did not run.
    Simulated(S),
    /// The plan was authorized and applied.
    Applied(T),
}

impl<T, S> PlannedOutcome<T, S> {
    /// Returns `true` when the plan was simulated instead of applied.
    pub fn is_simulated(&self) -> bool {
        matches!(self, Self::Simulated(_))
    }

    /// Returns `true` when the plan was applied.
    pub fn is_applied(&self) -> bool {
        matches!(self, Self::Applied(_))
    }

    /// The simulation view, when the plan was simulated.
    pub fn simulated(&self) -> Option<&S> {
        match self {
            Self::Simulated(value) => Some(value),
            Self::Applied(_) => None,
        }
    }

    /// The apply output, when the plan was applied.
    pub fn applied(&self) -> Option<&T> {
        match self {
            Self::Simulated(_) => None,
            Self::Applied(value) => Some(value),
        }
    }
}

/// Confirmation callback for [`run_planned`]: asked with the prepared
/// plan, returns whether application may proceed.
pub type Confirmer<'a, P> = dyn FnMut(&P) -> Result<bool, CommandError> + 'a;

/// Supplies the facade-owned wording for typed gate failures that
/// carry no text of their own; every other failure passes verbatim.
fn with_facade_wording(error: CommandError) -> CommandError {
    match error.kind() {
        CommandErrorKind::ConfirmationRequired => {
            CommandError::from_parts_for_facade(error.kind(), CONFIRMATION_REQUIRED_TEXT)
        }
        CommandErrorKind::ConfirmationDeclined => {
            CommandError::from_parts_for_facade(error.kind(), CONFIRMATION_DECLINED_TEXT)
        }
        _ => error,
    }
}

/// Runs one planned command through the runtime-owned pipeline: prepares an immutable plan,
/// authorizes it, then simulates or applies.
///
/// The pipeline owns the order and the policy; the closures own only the domain work:
/// - `prepare` runs first and must not mutate domain state — its failure is the outcome,
///   and nothing else runs.
/// - The gate ([`planned_decision`]) decides from `authorization`. A dry run returns
///   `Simulated(simulate(&plan))` without evaluating protection or confirmation and without
///   applying — simulation has no domain side effects because apply never runs. A protection
///   error rejects the plan next; force never bypasses it.
/// - A plan that requires confirmation without it asks `confirm` when interaction is available:
///   no confirmer, a confirmer failure, or a declined prompt fails closed — nothing applies.
/// - Otherwise `apply` consumes the plan by value and receives the `authorization`, so force and
///   confirmed reach the domain's own conflict policy as inputs, never as handler-decided gates.
///
/// A handler declares `--dry-run`, `--yes`, and `--force` as ordinary flags, builds the
/// [`Authorization`] from them, and passes its prepare/simulate/apply steps here; the phase checks
/// happen inside dispatch exactly as for any handler. This pipeline is synchronous: an asynchronous
/// planned command composes the same gate with its own awaited steps instead of calling this
/// function. Failures from any closure propagate verbatim as the primary outcome.
pub fn run_planned<P, S, T>(
    authorization: Authorization,
    prepare: impl FnOnce() -> Result<P, CommandError>,
    simulate: impl FnOnce(&P) -> Result<S, CommandError>,
    apply: impl FnOnce(P, Authorization) -> Result<T, CommandError>,
    confirm: Option<&mut Confirmer<'_, P>>,
) -> Result<PlannedOutcome<T, S>, CommandError>
where
    P: Plan,
{
    // Runtime-owned planned pipeline.
    let plan = prepare()?;
    match planned_decision(&plan, authorization).map_err(with_facade_wording)? {
        PlannedDecision::Simulate => Ok(PlannedOutcome::Simulated(simulate(&plan)?)),
        PlannedDecision::ConfirmationRequired => {
            let Some(confirmer) = confirm else {
                return Err(CommandError::from_parts_for_facade(
                    CommandErrorKind::ConfirmationRequired,
                    "confirmation required but no confirmer is available",
                ));
            };
            if !confirmer(&plan)? {
                return Err(with_facade_wording(confirmation_declined()));
            }
            Ok(PlannedOutcome::Applied(apply(plan, authorization)?))
        }
        PlannedDecision::Apply => Ok(PlannedOutcome::Applied(apply(plan, authorization)?)),
    }
}

#[cfg(test)]
mod tests {

    use crate::core_contracts::error::CommandErrorKind;

    use super::{
        Authorization, Plan, PlannedDecision, PlannedOutcome, ProtectionBlocked,
        confirmation_declined, confirmation_required, planned_decision,
    };

    struct TestPlan {
        needs_confirmation: bool,
        protected: bool,
    }

    impl Plan for TestPlan {
        fn requires_confirmation(&self) -> bool {
            self.needs_confirmation
        }

        fn protection_error(&self) -> Option<ProtectionBlocked> {
            self.protected
                .then(|| ProtectionBlocked::new("target is protected"))
        }
    }

    fn test_plan(needs_confirmation: bool, protected: bool) -> TestPlan {
        TestPlan {
            needs_confirmation,
            protected,
        }
    }

    #[test]
    fn dry_run_decides_simulate_before_protection_or_confirmation() {
        let plan = test_plan(true, true);
        let authorization = Authorization::default().with_dry_run(true);

        assert_eq!(
            planned_decision(&plan, authorization).unwrap(),
            PlannedDecision::Simulate
        );
    }

    #[test]
    fn protection_blocks_apply_even_with_force_and_confirmation() {
        let plan = test_plan(false, true);
        let authorization = Authorization::default()
            .with_confirmed(true)
            .with_force(true)
            .with_interactive(true);

        let error = planned_decision(&plan, authorization).unwrap_err();
        assert_eq!(error.message(), "target is protected");
        assert_eq!(error.kind(), CommandErrorKind::ProtectionBlocked);
    }

    #[test]
    fn protection_is_decided_before_the_confirmation_gate() {
        let plan = test_plan(true, true);
        let authorization = Authorization::default();

        let error = planned_decision(&plan, authorization).unwrap_err();
        assert_eq!(error.message(), "target is protected");
    }

    #[test]
    fn interactive_unconfirmed_plan_decides_confirmation_required() {
        let plan = test_plan(true, false);
        let authorization = Authorization::default().with_interactive(true);

        assert_eq!(
            planned_decision(&plan, authorization).unwrap(),
            PlannedDecision::ConfirmationRequired
        );
    }

    #[test]
    fn noninteractive_unconfirmed_plan_fails_closed() {
        let plan = test_plan(true, false);
        let authorization = Authorization::default().with_force(true);

        let error = planned_decision(&plan, authorization).unwrap_err();
        assert_eq!(error.message(), "");
        assert_eq!(error.kind(), CommandErrorKind::ConfirmationRequired);
    }

    #[test]
    fn confirmed_or_unconditional_plans_decide_apply() {
        let authorization = Authorization::default().with_confirmed(true);
        assert_eq!(
            planned_decision(&test_plan(true, false), authorization).unwrap(),
            PlannedDecision::Apply
        );
        assert_eq!(
            planned_decision(&test_plan(false, false), Authorization::default()).unwrap(),
            PlannedDecision::Apply
        );
    }

    #[test]
    fn planned_gate_errors_are_typed_and_text_free() {
        let required = confirmation_required();
        assert_eq!(required.kind(), CommandErrorKind::ConfirmationRequired);
        assert_eq!(required.message(), "");

        let declined = confirmation_declined();
        assert_eq!(declined.kind(), CommandErrorKind::ConfirmationDeclined);
        assert_eq!(declined.message(), "");
    }

    #[test]
    fn planned_outcome_distinguishes_simulated_from_applied() {
        let simulated: PlannedOutcome<&str, &str> = PlannedOutcome::Simulated("would");
        assert!(simulated.is_simulated());
        assert!(!simulated.is_applied());
        assert_eq!(simulated.simulated(), Some(&"would"));
        assert_eq!(simulated.applied(), None);

        let applied: PlannedOutcome<&str, &str> = PlannedOutcome::Applied("done");
        assert!(applied.is_applied());
        assert!(!applied.is_simulated());
        assert_eq!(applied.applied(), Some(&"done"));
        assert_eq!(applied.simulated(), None);
    }
}
