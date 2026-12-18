//! Input-collision detection over public input declarations.
//!
//! One hash-indexed scan is the single source of truth: callers that
//! need only the first collision take the first collected entry.
//! Generated descriptors are validated when they are registered or
//! composed, where these scans run.

use std::collections::HashSet;

use super::input::{FlagSpec, InputKind, PublicInput};

/// The kind of collision between public input declarations.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum InputCollisionKind {
    /// Two inputs share the same effective name.
    DuplicateName,
    /// An alias conflicts with a name or another alias.
    DuplicateAlias,
    /// Two named options share the same short flag.
    DuplicateShort,
    /// A name conflicts with an alias.
    NameConflictsWithAlias,
}

/// A collision detected while validating public input declarations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InputCollision<'a> {
    /// The kind of collision.
    kind: InputCollisionKind,
    /// The colliding name or short flag.
    name: &'a str,
}

impl<'a> InputCollision<'a> {
    /// The kind of collision.
    pub const fn kind(&self) -> InputCollisionKind {
        self.kind
    }

    /// The colliding name or short flag.
    pub const fn name(&self) -> &'a str {
        self.name
    }
}

/// Hash-indexed spellings of one input scope: names, aliases, and short
/// flags.
struct InputSpellingsIndex<'a> {
    names: HashSet<&'a str>,
    aliases: HashSet<&'a str>,
    shorts: HashSet<char>,
}

impl<'a> InputSpellingsIndex<'a> {
    fn new(capacity: usize) -> Self {
        Self {
            names: HashSet::with_capacity(capacity),
            aliases: HashSet::with_capacity(capacity),
            shorts: HashSet::with_capacity(capacity),
        }
    }

    /// Builds the index from all leaf inputs, flattening groups.
    fn from_inputs(inputs: &'a [PublicInput<'a>]) -> Self {
        let mut index = Self::new(inputs.len());
        for_each_leaf(inputs, &mut |leaf| index.insert_leaf(leaf));
        index
    }

    fn insert_leaf(&mut self, leaf: PublicInput<'a>) {
        self.names.insert(leaf.name().as_str());
        if let InputKind::Flag(spec) = leaf.kind() {
            for alias in spec.aliases() {
                self.aliases.insert(alias.as_str());
            }
            if let Some(short) = spec.short() {
                self.shorts.insert(short.get());
            }
        }
    }

    fn contains_name(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn contains_alias(&self, alias: &str) -> bool {
        self.aliases.contains(alias)
    }

    fn contains_short(&self, short: char) -> bool {
        self.shorts.contains(&short)
    }
}

/// Reusable index of one input scope for repeated collision checks
/// against the same spellings.
pub struct InputScope<'a> {
    index: InputSpellingsIndex<'a>,
}

impl<'a> InputScope<'a> {
    /// Builds the scope from all leaf inputs, flattening groups.
    pub fn from_inputs(inputs: &'a [PublicInput<'a>]) -> Self {
        Self {
            index: InputSpellingsIndex::from_inputs(inputs),
        }
    }

    /// Returns the first collision between `inputs` and this scope.
    ///
    /// Checking never adds `inputs` to the scope, so repeated calls see
    /// the same spellings.
    pub fn first_collision<'b>(&self, inputs: &'b [PublicInput<'b>]) -> Option<InputCollision<'b>> {
        let mut collisions = Vec::new();
        check_against(inputs, &self.index, &mut collisions, Some(1));
        collisions.into_iter().next()
    }
}

/// Returns every collision among the effective inputs of a command, in
/// declaration order.
///
/// Group labels are structural; their members are scanned in place and
/// share the enclosing CLI scope. One pass reports each conflicting
/// occurrence once (linear in the number of spellings) instead of
/// stopping at the first.
pub fn input_collisions<'a>(inputs: &'a [PublicInput<'a>]) -> Vec<InputCollision<'a>> {
    let mut collisions = Vec::new();
    let mut index = InputSpellingsIndex::new(inputs.len());
    scan_inputs(inputs, &mut index, &mut collisions, None);
    collisions
}

/// Returns the first collision among the effective inputs of a command.
///
/// Stops scanning once the first collision is found; see
/// [`input_collisions`] for the full list and the grouping rules.
pub fn first_input_collision<'a>(inputs: &'a [PublicInput<'a>]) -> Option<InputCollision<'a>> {
    let mut collisions = Vec::new();
    let mut index = InputSpellingsIndex::new(inputs.len());
    scan_inputs(inputs, &mut index, &mut collisions, Some(1));
    collisions.into_iter().next()
}

/// Returns every collision between local inputs and inherited options.
///
/// The caller validates each set independently before calling this
/// function. Local and inherited inputs share the same spelling
/// channels and grouped-input rules as [`input_collisions`].
pub fn inherited_input_collisions<'a>(
    local: &'a [PublicInput<'a>],
    inherited: &'a [PublicInput<'a>],
) -> Vec<InputCollision<'a>> {
    let mut index = InputSpellingsIndex::from_inputs(inherited);
    let mut collisions = Vec::new();
    scan_inputs(local, &mut index, &mut collisions, None);
    collisions
}

/// Visits grouped inputs' leaf declarations in declaration order.
fn for_each_leaf<'a>(inputs: &[PublicInput<'a>], visit: &mut impl FnMut(PublicInput<'a>)) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => for_each_leaf(members, visit),
            _ => visit(*input),
        }
    }
}

/// Whether a scan that wanted at most `limit` collisions has enough.
fn reached_limit(collisions: &[InputCollision<'_>], limit: Option<usize>) -> bool {
    limit.is_some_and(|limit| collisions.len() >= limit)
}

/// Scans inputs in declaration order against the index: a group's
/// internal collisions are reported before its members are checked
/// against the enclosing scope, so the first collected collision
/// matches the historical first-collision order.
fn scan_inputs<'a>(
    inputs: &[PublicInput<'a>],
    index: &mut InputSpellingsIndex<'a>,
    collisions: &mut Vec<InputCollision<'a>>,
    limit: Option<usize>,
) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => {
                let mut internal = InputSpellingsIndex::new(members.len());
                scan_inputs(members, &mut internal, collisions, limit);
                if reached_limit(collisions, limit) {
                    return;
                }
                for_each_leaf(members, &mut |leaf| {
                    scan_leaf(leaf, index, collisions, false)
                });
                if reached_limit(collisions, limit) {
                    return;
                }
                for_each_leaf(members, &mut |leaf| index.insert_leaf(leaf));
            }
            _ => {
                scan_leaf(*input, index, collisions, true);
                index.insert_leaf(*input);
            }
        }
        if reached_limit(collisions, limit) {
            return;
        }
    }
}

/// Checks inputs against a scope without adding them to it: the same
/// grouping rules as [`scan_inputs`], read-only against `index`.
fn check_against<'a>(
    inputs: &[PublicInput<'a>],
    index: &InputSpellingsIndex<'_>,
    collisions: &mut Vec<InputCollision<'a>>,
    limit: Option<usize>,
) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => {
                let mut internal = InputSpellingsIndex::new(members.len());
                scan_inputs(members, &mut internal, collisions, limit);
                if reached_limit(collisions, limit) {
                    return;
                }
                for_each_leaf(members, &mut |leaf| {
                    scan_leaf(leaf, index, collisions, false)
                });
            }
            _ => scan_leaf(*input, index, collisions, true),
        }
        if reached_limit(collisions, limit) {
            return;
        }
    }
}

/// Records one collision.
fn report<'a>(collisions: &mut Vec<InputCollision<'a>>, kind: InputCollisionKind, name: &'a str) {
    collisions.push(InputCollision { kind, name });
}

/// Scans one leaf against the index, reporting every conflicting
/// occurrence once: self-alias checks first (unless `check_self` is off
/// for a group cross-check whose internal scan already ran), then
/// duplicate name, name-against-alias, alias-against-name/alias, and
/// short flag. Insertion into the index is the caller's step.
fn scan_leaf<'a>(
    leaf: PublicInput<'a>,
    index: &InputSpellingsIndex<'_>,
    collisions: &mut Vec<InputCollision<'a>>,
    check_self: bool,
) {
    let name = leaf.name().as_str();
    if check_self
        && let InputKind::Flag(FlagSpec {
            aliases: flag_aliases,
            ..
        }) = leaf.kind()
    {
        for (alias_index, alias) in flag_aliases.iter().enumerate() {
            let alias = alias.as_str();
            if flag_aliases[..alias_index]
                .iter()
                .any(|earlier| earlier.as_str() == alias)
            {
                report(collisions, InputCollisionKind::DuplicateAlias, alias);
            }
            if alias == name {
                report(
                    collisions,
                    InputCollisionKind::NameConflictsWithAlias,
                    alias,
                );
            }
        }
    }
    if index.contains_name(name) {
        report(collisions, InputCollisionKind::DuplicateName, name);
    } else if index.contains_alias(name) {
        report(collisions, InputCollisionKind::NameConflictsWithAlias, name);
    }
    if let InputKind::Flag(spec) = leaf.kind() {
        for alias in spec.aliases() {
            let alias = alias.as_str();
            if index.contains_name(alias) {
                report(
                    collisions,
                    InputCollisionKind::NameConflictsWithAlias,
                    alias,
                );
            } else if index.contains_alias(alias) {
                report(collisions, InputCollisionKind::DuplicateAlias, alias);
            }
        }
        if let Some(short) = spec.short()
            && index.contains_short(short.get())
        {
            report(collisions, InputCollisionKind::DuplicateShort, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        CommandName, FlagMode, FlagSpec, InputCollision, InputCollisionKind, InputKind,
        PublicInput, ShortFlag, ValidationRepresentability,
    };
    use crate::test_support::{flag_input, pos_input};

    fn first<'a>(inputs: &'a [PublicInput<'a>]) -> Option<InputCollision<'a>> {
        super::first_input_collision(inputs)
    }

    fn first_inherited<'a>(
        local: &'a [PublicInput<'a>],
        inherited: &'a [PublicInput<'a>],
    ) -> Option<InputCollision<'a>> {
        super::inherited_input_collisions(local, inherited)
            .into_iter()
            .next()
    }

    fn short_input(name: &'static str, short: char) -> PublicInput<'static> {
        PublicInput::new(
            CommandName::new(name),
            InputKind::Flag(FlagSpec::new(
                FlagMode::Value,
                Some(ShortFlag::new(short).unwrap()),
                &[],
                true,
                false,
            )),
            ValidationRepresentability::None,
        )
    }

    #[test]
    fn inherited_collision_covers_alias_and_direct_name() {
        let local = [pos_input("name")];
        let name_alias = [CommandName::new("name")];
        let inherited = [flag_input("verbose", &name_alias)];
        let collision = first_inherited(&local, &inherited).expect("alias collision");
        assert_eq!(collision.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(collision.name(), "name");

        let local = [flag_input("mode", &[])];
        let inherited = [flag_input("mode", &[])];
        let collision = first_inherited(&local, &inherited).expect("direct duplicate");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateName);

        let local = [pos_input("a")];
        let inherited = [pos_input("b")];
        assert_eq!(first_inherited(&local, &inherited), None);
    }

    #[test]
    fn overlap_reaches_later_group_members_and_aliases() {
        let members = [pos_input("one"), pos_input("two"), pos_input("three")];
        let grouped = PublicInput::new(
            CommandName::new("grp"),
            InputKind::Group {
                members: &members,
                help: None,
            },
            ValidationRepresentability::None,
        );
        let three = pos_input("three");
        let inputs = [grouped, three];
        let dup = first(&inputs).expect("group-a member 3");
        assert_eq!(dup.kind(), InputCollisionKind::DuplicateName);
        assert_eq!(dup.name(), "three");
        let inputs = [three, grouped];
        let dup = first(&inputs).expect("group-b member 3");
        assert_eq!(dup.kind(), InputCollisionKind::DuplicateName);

        let aliases = [
            CommandName::new("a1"),
            CommandName::new("a2"),
            CommandName::new("target"),
        ];
        let flagged = flag_input("mode", &aliases);
        let target = pos_input("target");
        let inputs = [flagged, target];
        let hit = first(&inputs).expect("alias loop reaches 3rd");
        assert_eq!(hit.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(hit.name(), "target");
        let inputs = [target, flagged];
        let hit = first(&inputs).expect("alias loop reaches 3rd");
        assert_eq!(hit.kind(), InputCollisionKind::NameConflictsWithAlias);

        let pair = [pos_input("x"), pos_input("y")];
        assert_eq!(first(&pair), None);
        let missing = pos_input("missing");
        let inputs = [grouped, missing];
        assert_eq!(first(&inputs), None);
        let inputs = [missing, grouped];
        assert_eq!(first(&inputs), None);
    }

    #[test]
    fn self_alias_collision_covers_duplicate_and_own_name() {
        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let dup = flag_input("mode", &dup_aliases);
        let inputs = [dup];
        let collision = first(&inputs).expect("duplicate alias");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateAlias);
        assert_eq!(collision.name(), "ship");

        let own_aliases = [CommandName::new("loud"), CommandName::new("verbose")];
        let own = flag_input("verbose", &own_aliases);
        let inputs = [own];
        let collision = first(&inputs).expect("alias equals own name");
        assert_eq!(collision.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(collision.name(), "verbose");

        let clean_aliases = [CommandName::new("loud"), CommandName::new("quiet")];
        let clean = flag_input("verbose", &clean_aliases);
        let inputs = [clean];
        assert_eq!(first(&inputs), None);
    }

    #[test]
    fn first_reported_collision_is_the_first_duplicate() {
        fn check(inputs: &[PublicInput<'_>], kind: InputCollisionKind, name: &str) {
            let collision = first(inputs).expect("collision");
            assert_eq!(collision.kind(), kind);
            assert_eq!(collision.name(), name);
        }

        check(
            &[pos_input("name"), pos_input("name")],
            InputCollisionKind::DuplicateName,
            "name",
        );
        check(
            &[
                flag_input("verbose", &[CommandName::new("name")]),
                pos_input("name"),
            ],
            InputCollisionKind::NameConflictsWithAlias,
            "name",
        );
        let inputs = [short_input("verbose", 'v'), short_input("version", 'v')];
        let collision = first(&inputs).expect("short-flag collision");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateShort);

        let members = [pos_input("x"), pos_input("x")];
        let grouped = PublicInput::new(
            CommandName::new("options"),
            InputKind::Group {
                members: &members,
                help: None,
            },
            ValidationRepresentability::None,
        );
        check(&[grouped], InputCollisionKind::DuplicateName, "x");

        let direct = pos_input("jobs");
        let members = [direct];
        let grouped = PublicInput::new(
            CommandName::new("options"),
            InputKind::Group {
                members: &members,
                help: None,
            },
            ValidationRepresentability::None,
        );
        for inputs in [[direct, grouped], [grouped, direct], [grouped, grouped]] {
            check(&inputs, InputCollisionKind::DuplicateName, "jobs");
        }
    }

    #[test]
    fn input_collisions_collect_every_conflict_in_order() {
        let inputs = [pos_input("x"), pos_input("x"), pos_input("x")];
        let collisions = super::input_collisions(&inputs);
        assert_eq!(collisions.len(), 2);
        assert!(collisions.iter().all(|collision| collision.kind()
            == InputCollisionKind::DuplicateName
            && collision.name() == "x"));

        let name_alias = [CommandName::new("name")];
        let inputs = [
            flag_input("verbose", &name_alias),
            pos_input("name"),
            pos_input("name"),
        ];
        let collisions = super::input_collisions(&inputs);
        let kinds: Vec<_> = collisions
            .iter()
            .map(|collision| (collision.kind(), collision.name()))
            .collect();
        assert_eq!(
            kinds,
            [
                (InputCollisionKind::NameConflictsWithAlias, "name"),
                (InputCollisionKind::DuplicateName, "name"),
            ]
        );

        let direct = pos_input("jobs");
        let members = [direct];
        let grouped = PublicInput::new(
            CommandName::new("options"),
            InputKind::Group {
                members: &members,
                help: None,
            },
            ValidationRepresentability::None,
        );
        let inputs = [grouped, direct];
        let collisions = super::input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateName);
        assert_eq!(collisions[0].name(), "jobs");

        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let inputs = [flag_input("mode", &dup_aliases)];
        let collisions = super::input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateAlias);
        assert_eq!(collisions[0].name(), "ship");

        let own_aliases = [CommandName::new("loud"), CommandName::new("verbose")];
        let inputs = [flag_input("verbose", &own_aliases)];
        let collisions = super::input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(
            collisions[0].kind(),
            InputCollisionKind::NameConflictsWithAlias
        );
        assert_eq!(collisions[0].name(), "verbose");

        let inputs = [short_input("verbose", 'v'), short_input("version", 'v')];
        let collisions = super::input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateShort);
        assert_eq!(collisions[0].name(), "version");

        assert!(super::input_collisions(&[pos_input("a"), flag_input("b", &[])]).is_empty());
    }

    #[test]
    fn inherited_collisions_collect_local_against_inherited() {
        let name_alias = [CommandName::new("name")];
        let inherited = [flag_input("verbose", &name_alias), flag_input("mode", &[])];
        let local = [pos_input("name"), flag_input("mode", &[])];
        let collisions = super::inherited_input_collisions(&local, &inherited);
        let kinds: Vec<_> = collisions
            .iter()
            .map(|collision| (collision.kind(), collision.name()))
            .collect();
        assert_eq!(
            kinds,
            [
                (InputCollisionKind::NameConflictsWithAlias, "name"),
                (InputCollisionKind::DuplicateName, "mode"),
            ]
        );
        let clean_local = [pos_input("a")];
        let clean_inherited = [pos_input("b")];
        assert!(super::inherited_input_collisions(&clean_local, &clean_inherited).is_empty());
    }

    #[test]
    fn reusable_scope_checks_without_absorbing_local_inputs() {
        let inherited = [flag_input("mode", &[])];
        let scope = super::InputScope::from_inputs(&inherited);

        let colliding = [pos_input("mode")];
        assert_eq!(
            scope.first_collision(&colliding).map(|hit| hit.kind()),
            Some(InputCollisionKind::DuplicateName)
        );

        let clean = [pos_input("other")];
        assert_eq!(scope.first_collision(&clean), None);
        // The first check did not add the colliding set to the scope.
        assert_eq!(
            scope.first_collision(&colliding).map(|hit| hit.kind()),
            Some(InputCollisionKind::DuplicateName)
        );
    }

    #[test]
    fn first_matches_first_of_all_for_grouped_inputs() {
        let members_alias = [CommandName::new("x")];
        let members = [flag_input("a", &members_alias), pos_input("a")];
        let grouped = PublicInput::new(
            CommandName::new("grp"),
            InputKind::Group {
                members: &members,
                help: None,
            },
            ValidationRepresentability::None,
        );
        let inputs = [pos_input("x"), grouped];
        assert_eq!(
            super::input_collisions(&inputs).first().copied(),
            first(&inputs)
        );
    }
}
