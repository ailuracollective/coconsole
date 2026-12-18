//! Input-collision detection over public input declarations.
//!
//! One hash-indexed scan is the single source of truth: the
//! first-collision helpers are thin views over the collect-all scans.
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

/// Returns the first collision among the effective inputs of a command.
///
/// Group labels are structural; their members are scanned in place and
/// share the enclosing CLI scope. Runtime view over
/// [`all_input_collisions`]: generated descriptors are validated when
/// they are registered, never in `const` context.
pub fn first_input_collision<'a>(inputs: &'a [PublicInput<'a>]) -> Option<InputCollision<'a>> {
    all_input_collisions(inputs).into_iter().next()
}

/// Returns the first collision between local inputs and inherited options.
///
/// The caller validates each set independently before calling this
/// function. Local and inherited inputs share the same spelling
/// channels and grouped-input rules as [`first_input_collision`].
pub fn first_inherited_input_collision<'a>(
    local: &'a [PublicInput<'a>],
    inherited: &'a [PublicInput<'a>],
) -> Option<InputCollision<'a>> {
    all_inherited_input_collisions(local, inherited)
        .into_iter()
        .next()
}

/// Hash-indexed spellings of one input scope, reusable by validation
/// and lookup: names, aliases, and short flags.
pub struct InputSpellingsIndex<'a> {
    names: HashSet<&'a str>,
    aliases: HashSet<&'a str>,
    shorts: HashSet<char>,
}

impl<'a> InputSpellingsIndex<'a> {
    /// Creates an empty index.
    pub fn new() -> Self {
        Self {
            names: HashSet::new(),
            aliases: HashSet::new(),
            shorts: HashSet::new(),
        }
    }

    /// Builds the index from all leaf inputs, flattening groups in place.
    pub fn from_inputs(inputs: &'a [PublicInput<'a>]) -> Self {
        let mut leaves = Vec::new();
        flatten_inputs(inputs, &mut leaves);
        let mut index = Self::new();
        for leaf in &leaves {
            index.insert_leaf(*leaf);
        }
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

    /// Whether a name is present in the indexed scope.
    pub fn contains_name(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// Whether an alias is present in the indexed scope.
    pub fn contains_alias(&self, alias: &str) -> bool {
        self.aliases.contains(alias)
    }

    /// Whether a short flag is present in the indexed scope.
    pub fn contains_short(&self, short: char) -> bool {
        self.shorts.contains(&short)
    }
}

impl Default for InputSpellingsIndex<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns every collision among the effective inputs of a command, in
/// declaration order.
///
/// Group labels are structural; their members are scanned in place and
/// share the enclosing CLI scope. One pass reports each conflicting
/// occurrence once (linear in the number of spellings) instead of
/// stopping at the first.
pub fn all_input_collisions<'a>(inputs: &'a [PublicInput<'a>]) -> Vec<InputCollision<'a>> {
    let mut collisions = Vec::new();
    let mut index = InputSpellingsIndex::new();
    scan_inputs(inputs, &mut index, &mut collisions);
    collisions
}

/// Returns every collision between local inputs and inherited options.
///
/// The caller validates each set independently before calling this
/// function. Local and inherited inputs share the same spelling
/// channels and grouped-input rules as [`all_input_collisions`].
pub fn all_inherited_input_collisions<'a>(
    local: &'a [PublicInput<'a>],
    inherited: &'a [PublicInput<'a>],
) -> Vec<InputCollision<'a>> {
    let mut index = InputSpellingsIndex::from_inputs(inherited);
    let mut collisions = Vec::new();
    scan_inputs(local, &mut index, &mut collisions);
    collisions
}

/// Flattens grouped inputs to their leaf declarations, in place.
fn flatten_inputs<'a>(inputs: &'a [PublicInput<'a>], out: &mut Vec<PublicInput<'a>>) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => flatten_inputs(members, out),
            _ => out.push(*input),
        }
    }
}

/// Scans inputs in declaration order against the index: a group's
/// internal collisions are reported before its members are checked
/// against the enclosing scope, so the first collected collision
/// matches the historical first-collision order.
fn scan_inputs<'a>(
    inputs: &[PublicInput<'a>],
    index: &mut InputSpellingsIndex<'a>,
    collisions: &mut Vec<InputCollision<'a>>,
) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => {
                let mut internal = InputSpellingsIndex::new();
                scan_inputs(members, &mut internal, collisions);
                let mut leaves = Vec::new();
                flatten_inputs(members, &mut leaves);
                for leaf in &leaves {
                    scan_leaf(*leaf, index, collisions, false);
                }
                for leaf in &leaves {
                    index.insert_leaf(*leaf);
                }
            }
            _ => {
                scan_leaf(*input, index, collisions, true);
                index.insert_leaf(*input);
            }
        }
    }
}

/// Scans one leaf against the index, reporting every conflicting
/// occurrence once: self-alias checks first (unless `check_self` is off
/// for a group cross-check whose internal scan already ran), then
/// duplicate name, name-against-alias, alias-against-name/alias, and
/// short flag. Insertion into the index is the caller's step.
fn scan_leaf<'a>(
    leaf: PublicInput<'a>,
    index: &InputSpellingsIndex<'a>,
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
                collisions.push(InputCollision {
                    kind: InputCollisionKind::DuplicateAlias,
                    name: alias,
                });
            }
            if alias == name {
                collisions.push(InputCollision {
                    kind: InputCollisionKind::NameConflictsWithAlias,
                    name: alias,
                });
            }
        }
    }
    if index.contains_name(name) {
        collisions.push(InputCollision {
            kind: InputCollisionKind::DuplicateName,
            name,
        });
    } else if index.contains_alias(name) {
        collisions.push(InputCollision {
            kind: InputCollisionKind::NameConflictsWithAlias,
            name,
        });
    }
    if let InputKind::Flag(spec) = leaf.kind() {
        for alias in spec.aliases() {
            let alias = alias.as_str();
            if index.contains_name(alias) {
                collisions.push(InputCollision {
                    kind: InputCollisionKind::NameConflictsWithAlias,
                    name: alias,
                });
            } else if index.contains_alias(alias) {
                collisions.push(InputCollision {
                    kind: InputCollisionKind::DuplicateAlias,
                    name: alias,
                });
            }
        }
        if let Some(short) = spec.short()
            && index.contains_short(short.get())
        {
            collisions.push(InputCollision {
                kind: InputCollisionKind::DuplicateShort,
                name,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        CommandName, FlagMode, FlagSpec, InputCollisionKind, InputKind, PublicInput, ShortFlag,
        ValidationRepresentability, first_inherited_input_collision, first_input_collision,
    };
    use crate::test_support::{flag_input, pos_input};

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
        let collision =
            first_inherited_input_collision(&local, &inherited).expect("alias collision");
        assert_eq!(collision.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(collision.name(), "name");

        let local = [flag_input("mode", &[])];
        let inherited = [flag_input("mode", &[])];
        let collision =
            first_inherited_input_collision(&local, &inherited).expect("direct duplicate");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateName);

        let local = [pos_input("a")];
        let inherited = [pos_input("b")];
        assert_eq!(first_inherited_input_collision(&local, &inherited), None);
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
        let dup = first_input_collision(&inputs).expect("group-a member 3");
        assert_eq!(dup.kind(), InputCollisionKind::DuplicateName);
        assert_eq!(dup.name(), "three");
        let inputs = [three, grouped];
        let dup = first_input_collision(&inputs).expect("group-b member 3");
        assert_eq!(dup.kind(), InputCollisionKind::DuplicateName);

        let aliases = [
            CommandName::new("a1"),
            CommandName::new("a2"),
            CommandName::new("target"),
        ];
        let flagged = flag_input("mode", &aliases);
        let target = pos_input("target");
        let inputs = [flagged, target];
        let hit = first_input_collision(&inputs).expect("alias loop reaches 3rd");
        assert_eq!(hit.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(hit.name(), "target");
        let inputs = [target, flagged];
        let hit = first_input_collision(&inputs).expect("alias loop reaches 3rd");
        assert_eq!(hit.kind(), InputCollisionKind::NameConflictsWithAlias);

        let pair = [pos_input("x"), pos_input("y")];
        assert_eq!(first_input_collision(&pair), None);
        let missing = pos_input("missing");
        let inputs = [grouped, missing];
        assert_eq!(first_input_collision(&inputs), None);
        let inputs = [missing, grouped];
        assert_eq!(first_input_collision(&inputs), None);
    }

    #[test]
    fn self_alias_collision_covers_duplicate_and_own_name() {
        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let dup = flag_input("mode", &dup_aliases);
        let inputs = [dup];
        let collision = first_input_collision(&inputs).expect("duplicate alias");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateAlias);
        assert_eq!(collision.name(), "ship");

        let own_aliases = [CommandName::new("loud"), CommandName::new("verbose")];
        let own = flag_input("verbose", &own_aliases);
        let inputs = [own];
        let collision = first_input_collision(&inputs).expect("alias equals own name");
        assert_eq!(collision.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(collision.name(), "verbose");

        let clean_aliases = [CommandName::new("loud"), CommandName::new("quiet")];
        let clean = flag_input("verbose", &clean_aliases);
        let inputs = [clean];
        assert_eq!(first_input_collision(&inputs), None);
    }

    #[test]
    fn first_input_collision_reports_the_first_duplicate() {
        fn check(inputs: &[PublicInput<'_>], kind: InputCollisionKind, name: &str) {
            let collision = first_input_collision(inputs).expect("collision");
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
        let collision = first_input_collision(&inputs).expect("short-flag collision");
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
    fn all_input_collisions_collects_every_conflict_in_order() {
        let inputs = [pos_input("x"), pos_input("x"), pos_input("x")];
        let collisions = super::all_input_collisions(&inputs);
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
        let collisions = super::all_input_collisions(&inputs);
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
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateName);
        assert_eq!(collisions[0].name(), "jobs");

        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let inputs = [flag_input("mode", &dup_aliases)];
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateAlias);
        assert_eq!(collisions[0].name(), "ship");

        let own_aliases = [CommandName::new("loud"), CommandName::new("verbose")];
        let inputs = [flag_input("verbose", &own_aliases)];
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(
            collisions[0].kind(),
            InputCollisionKind::NameConflictsWithAlias
        );
        assert_eq!(collisions[0].name(), "verbose");

        let inputs = [short_input("verbose", 'v'), short_input("version", 'v')];
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateShort);
        assert_eq!(collisions[0].name(), "version");

        assert!(super::all_input_collisions(&[pos_input("a"), flag_input("b", &[])]).is_empty());
    }

    #[test]
    fn all_inherited_collisions_collect_local_against_inherited() {
        let name_alias = [CommandName::new("name")];
        let inherited = [flag_input("verbose", &name_alias), flag_input("mode", &[])];
        let local = [pos_input("name"), flag_input("mode", &[])];
        let collisions = super::all_inherited_input_collisions(&local, &inherited);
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
        assert!(super::all_inherited_input_collisions(&clean_local, &clean_inherited).is_empty());
    }

    #[test]
    fn all_first_matches_const_first_for_grouped_inputs() {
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
            super::all_input_collisions(&inputs).first().copied(),
            first_input_collision(&inputs)
        );
    }
}
