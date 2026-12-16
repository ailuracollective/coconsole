//! Input-collision detection over public input declarations.

use std::collections::HashSet;

use super::input::{InputKind, PublicInput};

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

/// The kind of collision between public input declarations.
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

/// Returns the first collision among the effective inputs of a command.
///
/// Group labels are structural; their members share the enclosing CLI scope.
pub const fn first_input_collision<'a>(
    inputs: &'a [PublicInput<'a>],
) -> Option<InputCollision<'a>> {
    let mut i = 0;
    while i < inputs.len() {
        let current = inputs[i];
        let local = match current.kind() {
            InputKind::Group { members } => first_input_collision(members),
            _ => self_alias_collision(current),
        };
        if local.is_some() {
            return local;
        }
        let earlier = collision_with_previous(inputs, i);
        if earlier.is_some() {
            return earlier;
        }
        i += 1;
    }
    None
}

/// Returns the first collision between local inputs and inherited options.
///
/// The caller validates each set independently before calling this function.
/// Local and inherited inputs share the same spelling channels and grouped-input
/// rules.
pub fn first_inherited_input_collision<'a>(
    local: &'a [PublicInput<'a>],
    inherited: &'a [PublicInput<'a>],
) -> Option<InputCollision<'a>> {
    local.iter().find_map(|current| {
        inherited
            .iter()
            .find_map(|option| overlap(*current, *option))
    })
}

/// Returns every collision among the effective inputs of a command, in
/// declaration order.
///
/// Group labels are structural; their members are scanned in place and
/// share the enclosing CLI scope. Runtime counterpart of
/// [`first_input_collision`]: that `const fn` stays for static and
/// generated contexts, while composition-time callers use this scan so
/// one pass reports each conflicting occurrence once (hash-indexed,
/// linear in the number of spellings) instead of stopping at the first.
pub fn all_input_collisions<'a>(inputs: &'a [PublicInput<'a>]) -> Vec<InputCollision<'a>> {
    let mut collisions = Vec::new();
    scan_inputs(
        inputs,
        &mut HashSet::new(),
        &mut HashSet::new(),
        &mut HashSet::new(),
        &mut collisions,
    );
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
    let mut inherited_leaves = Vec::new();
    flatten_inputs(inherited, &mut inherited_leaves);
    let mut names = HashSet::new();
    let mut aliases = HashSet::new();
    let mut shorts = HashSet::new();
    for leaf in &inherited_leaves {
        insert_leaf_spellings(*leaf, &mut names, &mut aliases, &mut shorts);
    }
    let mut collisions = Vec::new();
    scan_inputs(
        local,
        &mut names,
        &mut aliases,
        &mut shorts,
        &mut collisions,
    );
    collisions
}

/// Flattens grouped inputs to their leaf declarations, in place.
fn flatten_inputs<'a>(inputs: &'a [PublicInput<'a>], out: &mut Vec<PublicInput<'a>>) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members } => flatten_inputs(members, out),
            _ => out.push(*input),
        }
    }
}

/// Records one leaf's name, aliases, and short flag in the scan indexes.
fn insert_leaf_spellings<'a>(
    leaf: PublicInput<'a>,
    names: &mut HashSet<&'a str>,
    aliases: &mut HashSet<&'a str>,
    shorts: &mut HashSet<char>,
) {
    names.insert(leaf.name().as_str());
    if let InputKind::Flag {
        aliases: flag_aliases,
        short,
        ..
    } = leaf.kind()
    {
        for alias in flag_aliases {
            aliases.insert(alias.as_str());
        }
        if let Some(short) = short {
            shorts.insert(short.get());
        }
    }
}

/// Scans inputs in declaration order against the indexes, mirroring
/// [`first_input_collision`] traversal: a group's internal collisions
/// are reported before its members are checked against the enclosing
/// scope, so the first collected collision matches the const first.
fn scan_inputs<'a>(
    inputs: &[PublicInput<'a>],
    names: &mut HashSet<&'a str>,
    aliases: &mut HashSet<&'a str>,
    shorts: &mut HashSet<char>,
    collisions: &mut Vec<InputCollision<'a>>,
) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members } => {
                scan_inputs(
                    members,
                    &mut HashSet::new(),
                    &mut HashSet::new(),
                    &mut HashSet::new(),
                    collisions,
                );
                let mut leaves = Vec::new();
                flatten_inputs(members, &mut leaves);
                for leaf in &leaves {
                    scan_leaf(*leaf, names, aliases, shorts, collisions, false);
                }
                for leaf in &leaves {
                    insert_leaf_spellings(*leaf, names, aliases, shorts);
                }
            }
            _ => {
                scan_leaf(*input, names, aliases, shorts, collisions, true);
                insert_leaf_spellings(*input, names, aliases, shorts);
            }
        }
    }
}

/// Scans one leaf against the indexes, reporting every conflicting
/// occurrence once, in the same per-input precedence as
/// [`first_input_collision`]: self-alias checks first (unless `check_self`
/// is off for a group cross-check whose internal scan already ran),
/// then duplicate name, name-against-alias, alias-against-name/alias,
/// and short flag. Insertion into the indexes is the caller's step.
fn scan_leaf<'a>(
    leaf: PublicInput<'a>,
    names: &mut HashSet<&'a str>,
    aliases: &mut HashSet<&'a str>,
    shorts: &mut HashSet<char>,
    collisions: &mut Vec<InputCollision<'a>>,
    check_self: bool,
) {
    let name = leaf.name().as_str();
    if check_self
        && let InputKind::Flag {
            aliases: flag_aliases,
            ..
        } = leaf.kind()
    {
        for (index, alias) in flag_aliases.iter().enumerate() {
            let alias = alias.as_str();
            if flag_aliases[..index]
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
    if names.contains(name) {
        collisions.push(InputCollision {
            kind: InputCollisionKind::DuplicateName,
            name,
        });
    } else if aliases.contains(name) {
        collisions.push(InputCollision {
            kind: InputCollisionKind::NameConflictsWithAlias,
            name,
        });
    }
    if let InputKind::Flag {
        aliases: flag_aliases,
        short,
        ..
    } = leaf.kind()
    {
        for alias in flag_aliases {
            let alias = alias.as_str();
            if names.contains(alias) {
                collisions.push(InputCollision {
                    kind: InputCollisionKind::NameConflictsWithAlias,
                    name: alias,
                });
            } else if aliases.contains(alias) {
                collisions.push(InputCollision {
                    kind: InputCollisionKind::DuplicateAlias,
                    name: alias,
                });
            }
        }
        if let Some(short) = short
            && shorts.contains(&short.get())
        {
            collisions.push(InputCollision {
                kind: InputCollisionKind::DuplicateShort,
                name,
            });
        }
    }
}

/// Tests one declaration against earlier declarations in the same command scope.
pub const fn input_conflicts_with_previous(inputs: &[PublicInput<'_>], index: usize) -> bool {
    index < inputs.len() && collision_with_previous(inputs, index).is_some()
}

/// First collision between `inputs[index]` and any earlier input.
const fn collision_with_previous<'a>(
    inputs: &'a [PublicInput<'a>],
    index: usize,
) -> Option<InputCollision<'a>> {
    let mut previous = 0;
    while previous < index {
        let collision = overlap(inputs[index], inputs[previous]);
        if collision.is_some() {
            return collision;
        }
        previous += 1;
    }
    None
}

/// Collision between two inputs, recursing into group members.
const fn overlap<'a>(a: PublicInput<'a>, b: PublicInput<'a>) -> Option<InputCollision<'a>> {
    if let InputKind::Group { members } = a.kind() {
        let mut i = 0;
        while i < members.len() {
            let collision = overlap(members[i], b);
            if collision.is_some() {
                return collision;
            }
            i += 1;
        }
        return None;
    }
    if let InputKind::Group { members } = b.kind() {
        let mut i = 0;
        while i < members.len() {
            let collision = overlap(a, members[i]);
            if collision.is_some() {
                return collision;
            }
            i += 1;
        }
        return None;
    }
    let a_name = a.name().as_str();
    let b_name = b.name().as_str();
    if str_eq(a_name, b_name) {
        return Some(InputCollision {
            kind: InputCollisionKind::DuplicateName,
            name: a_name,
        });
    }
    if aliases_contain(b.kind(), a_name) {
        return Some(InputCollision {
            kind: InputCollisionKind::NameConflictsWithAlias,
            name: a_name,
        });
    }
    if let InputKind::Flag { short, aliases, .. } = a.kind() {
        let mut i = 0;
        while i < aliases.len() {
            let alias = aliases[i].as_str();
            if str_eq(alias, b_name) {
                return Some(InputCollision {
                    kind: InputCollisionKind::NameConflictsWithAlias,
                    name: alias,
                });
            }
            if aliases_contain(b.kind(), alias) {
                return Some(InputCollision {
                    kind: InputCollisionKind::DuplicateAlias,
                    name: alias,
                });
            }
            i += 1;
        }
        if let (
            Some(short),
            InputKind::Flag {
                short: Some(earlier),
                ..
            },
        ) = (short, b.kind())
            && short.get() == earlier.get()
        {
            return Some(InputCollision {
                kind: InputCollisionKind::DuplicateShort,
                name: a_name,
            });
        }
    }
    None
}

/// Collision of an input's own name, alias, or short flag with itself.
const fn self_alias_collision(input: PublicInput<'_>) -> Option<InputCollision<'_>> {
    if let InputKind::Flag { aliases, .. } = input.kind() {
        let mut i = 0;
        while i < aliases.len() {
            let alias = aliases[i].as_str();
            let mut j = 0;
            while j < i {
                if str_eq(alias, aliases[j].as_str()) {
                    return Some(InputCollision {
                        kind: InputCollisionKind::DuplicateAlias,
                        name: alias,
                    });
                }
                j += 1;
            }
            if str_eq(alias, input.name().as_str()) {
                return Some(InputCollision {
                    kind: InputCollisionKind::NameConflictsWithAlias,
                    name: alias,
                });
            }
            i += 1;
        }
    }
    None
}

/// Byte-string equality for const contexts.
const fn str_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether the input kind's aliases contain `name`.
const fn aliases_contain(kind: InputKind<'_>, name: &str) -> bool {
    if let InputKind::Flag { aliases, .. } = kind {
        let mut i = 0;
        while i < aliases.len() {
            if str_eq(aliases[i].as_str(), name) {
                return true;
            }
            i += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::{
        CommandName, FlagMode, InputCollisionKind, InputKind, PublicInput, ShortFlag, Validation,
        first_inherited_input_collision, first_input_collision,
    };
    use super::input_conflicts_with_previous;
    use crate::test_support::{flag_input, pos_input};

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
    fn input_conflicts_with_previous_respects_bounds_and_earlier_index() {
        let distinct = [pos_input("a"), pos_input("b"), pos_input("c")];
        assert!(!super::input_conflicts_with_previous(&distinct, 0));
        assert!(!super::input_conflicts_with_previous(&distinct, 1));
        assert!(!super::input_conflicts_with_previous(&distinct, 2));
        assert!(!super::input_conflicts_with_previous(&distinct, 3));

        let duplicated = [pos_input("a"), pos_input("b"), pos_input("b")];
        assert!(!super::input_conflicts_with_previous(&duplicated, 1));
        assert!(super::input_conflicts_with_previous(&duplicated, 2));
        assert_eq!(
            super::collision_with_previous(&duplicated, 2)
                .expect("collision with index 1")
                .name(),
            "b"
        );
        assert_eq!(super::collision_with_previous(&distinct, 2), None);
    }

    #[test]
    fn overlap_reaches_later_group_members_and_aliases() {
        let members = [pos_input("one"), pos_input("two"), pos_input("three")];
        let grouped = PublicInput::new(
            CommandName::new("grp"),
            InputKind::Group { members: &members },
            Validation::None,
        );
        let dup = super::overlap(grouped, pos_input("three")).expect("group-a member 3");
        assert_eq!(dup.kind(), InputCollisionKind::DuplicateName);
        assert_eq!(dup.name(), "three");
        let dup = super::overlap(pos_input("three"), grouped).expect("group-b member 3");
        assert_eq!(dup.kind(), InputCollisionKind::DuplicateName);

        let aliases = [
            CommandName::new("a1"),
            CommandName::new("a2"),
            CommandName::new("target"),
        ];
        let flagged = flag_input("mode", &aliases);
        let hit = super::overlap(flagged, pos_input("target")).expect("alias loop reaches 3rd");
        assert_eq!(hit.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(hit.name(), "target");
        let hit =
            super::overlap(pos_input("target"), flagged).expect("aliases_contain reaches 3rd");
        assert_eq!(hit.kind(), InputCollisionKind::NameConflictsWithAlias);

        assert_eq!(super::overlap(pos_input("x"), pos_input("y")), None);
        assert_eq!(super::overlap(grouped, pos_input("missing")), None);
        assert_eq!(super::overlap(pos_input("missing"), grouped), None);
        assert!(super::aliases_contain(flagged.kind(), "target"));
        assert!(!super::aliases_contain(flagged.kind(), "missing"));
    }

    #[test]
    fn self_alias_collision_covers_duplicate_and_own_name() {
        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let dup = flag_input("mode", &dup_aliases);
        let collision = super::self_alias_collision(dup).expect("duplicate alias");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateAlias);
        assert_eq!(collision.name(), "ship");

        let own_aliases = [CommandName::new("loud"), CommandName::new("verbose")];
        let own = flag_input("verbose", &own_aliases);
        let collision = super::self_alias_collision(own).expect("alias equals own name");
        assert_eq!(collision.kind(), InputCollisionKind::NameConflictsWithAlias);
        assert_eq!(collision.name(), "verbose");

        let clean_aliases = [CommandName::new("loud"), CommandName::new("quiet")];
        let clean = flag_input("verbose", &clean_aliases);
        assert_eq!(super::self_alias_collision(clean), None);
    }

    #[test]
    fn first_input_collision_reports_the_first_duplicate() {
        fn check(inputs: &[PublicInput<'_>], kind: InputCollisionKind, name: &str) {
            let collision = first_input_collision(inputs).expect("collision");
            assert_eq!(collision.kind(), kind);
            assert_eq!(collision.name(), name);
        }

        // Duplicate effective names.
        check(
            &[pos_input("name"), pos_input("name")],
            InputCollisionKind::DuplicateName,
            "name",
        );
        // An alias conflicts with a later name.
        check(
            &[
                flag_input("verbose", &[CommandName::new("name")]),
                pos_input("name"),
            ],
            InputCollisionKind::NameConflictsWithAlias,
            "name",
        );
        // Duplicate short flags.
        let short = |name: &'static str| {
            PublicInput::new(
                CommandName::new(name),
                InputKind::Flag {
                    mode: FlagMode::Value,
                    repeatable: false,
                    short: Some(ShortFlag::new('v').unwrap()),
                    aliases: &[],
                    required: true,
                },
                Validation::None,
            )
        };
        let inputs = [short("verbose"), short("version")];
        let collision = first_input_collision(&inputs).expect("short-flag collision");
        assert_eq!(collision.kind(), InputCollisionKind::DuplicateShort);
        // A collision inside a group is reported at the top level.
        let members = [pos_input("x"), pos_input("x")];
        let grouped = PublicInput::new(
            CommandName::new("options"),
            InputKind::Group { members: &members },
            Validation::None,
        );
        check(&[grouped], InputCollisionKind::DuplicateName, "x");
        // Group members share the enclosing CLI scope.
        let direct = pos_input("jobs");
        let members = [direct];
        let grouped = PublicInput::new(
            CommandName::new("options"),
            InputKind::Group { members: &members },
            Validation::None,
        );
        for inputs in [[direct, grouped], [grouped, direct], [grouped, grouped]] {
            check(&inputs, InputCollisionKind::DuplicateName, "jobs");
            assert!(input_conflicts_with_previous(&inputs, 1));
        }
    }

    #[test]
    fn all_input_collisions_collects_every_conflict_in_order() {
        // Each subsequent duplicate name is reported once.
        let inputs = [pos_input("x"), pos_input("x"), pos_input("x")];
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 2);
        assert!(collisions.iter().all(|collision| collision.kind()
            == InputCollisionKind::DuplicateName
            && collision.name() == "x"));

        // An alias conflicts with the first later name; the repeated
        // name is then a plain duplicate.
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

        // Group members share the enclosing scope.
        let direct = pos_input("jobs");
        let members = [direct];
        let grouped = PublicInput::new(
            CommandName::new("options"),
            InputKind::Group { members: &members },
            Validation::None,
        );
        let inputs = [grouped, direct];
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateName);
        assert_eq!(collisions[0].name(), "jobs");

        // Self-conflicts: duplicate alias and alias-equals-own-name.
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

        // Duplicate short flags report against the later long name.
        let short = |name: &'static str| {
            PublicInput::new(
                CommandName::new(name),
                InputKind::Flag {
                    mode: FlagMode::Value,
                    repeatable: false,
                    short: Some(ShortFlag::new('v').unwrap()),
                    aliases: &[],
                    required: true,
                },
                Validation::None,
            )
        };
        let inputs = [short("verbose"), short("version")];
        let collisions = super::all_input_collisions(&inputs);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].kind(), InputCollisionKind::DuplicateShort);
        assert_eq!(collisions[0].name(), "version");

        // Clean inputs collect nothing.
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
            InputKind::Group { members: &members },
            Validation::None,
        );
        let inputs = [pos_input("x"), grouped];
        assert_eq!(
            super::all_input_collisions(&inputs).first().copied(),
            first_input_collision(&inputs)
        );
    }
}
