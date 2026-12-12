//! GGG's passive-tree export (`grindinggear/poe2-skilltree-export`,
//! `data.json`). Nodes are keyed by the integer id Path of Building stores;
//! each carries the string `id` the game logs and the Build Planner uses.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::Deserialize;
use serde_json::Value;

pub const TREE_EXPORT_URL: &str =
    "https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/master/data.json";

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TreeNode {
    /// `PassiveSkills` id, e.g. `ranger_huntress_notable2`. 240 nodes in the
    /// 0.5.5 export have `"id": null`; those read as empty and are never
    /// written to planner files.
    #[serde(default, deserialize_with = "null_as_empty")]
    pub id: String,
    #[serde(default)]
    pub skill: u32,
    #[serde(default)]
    pub name: String,
    /// Set on ascendancy nodes, e.g. `Ranger1`.
    #[serde(default, rename = "ascendancyId")]
    pub ascendancy_id: Option<String>,
    #[serde(default, rename = "isAscendancyStart")]
    pub is_ascendancy_start: bool,
    /// Present on the class start nodes.
    #[serde(default, rename = "classStartIndex")]
    pub class_start_index: Option<Value>,
    #[serde(default, rename = "isFree")]
    pub is_free: bool,
    #[serde(default, rename = "isNotable")]
    pub is_notable: bool,
    #[serde(default, rename = "isKeystone")]
    pub is_keystone: bool,
    #[serde(default)]
    pub stats: Vec<String>,
    /// The node's art in the export's sprite sheet (`Art/2DArt/SkillIcons/….png`).
    #[serde(default, deserialize_with = "null_as_empty")]
    pub icon: String,
    #[serde(default, deserialize_with = "node_ids")]
    pub out: Vec<u32>,
    #[serde(default, rename = "in", deserialize_with = "node_ids")]
    pub inbound: Vec<u32>,
    #[serde(default, rename = "isJewelSocket")]
    pub is_jewel_socket: bool,
    /// Only granted by blight anointments; never on a path.
    #[serde(default, rename = "isBlighted")]
    pub is_blighted: bool,
    /// One of several "choose one" ascendancy nodes under `choice_parent`.
    #[serde(default, rename = "isMultipleChoiceOption")]
    pub is_choice_option: bool,
    #[serde(default, rename = "multipleChoiceParent", deserialize_with = "node_id_opt")]
    pub choice_parent: Option<u32>,
    /// The options of a "choose one" node as the 1.0 export lists them: each
    /// is a `skillOverrides` entry (Far Shot and Point Blank under the
    /// Deadeye's Projectile Proximity Specialisation).
    #[serde(default, rename = "variantEffects")]
    pub variants: Vec<Variant>,
    /// Nodes only some ascendancies can take (`{"ascendancy": "Druid1"}`).
    #[serde(default, rename = "unlockConstraint")]
    pub unlock_constraint: Option<UnlockConstraint>,
    /// "+5 to any Attribute": the player picks Strength, Dexterity or Intelligence.
    #[serde(default, rename = "isGenericAttribute")]
    pub is_generic_attribute: bool,
    /// Position on the tree (export coordinates).
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    /// Set on a class's own version of a node near its start: the class that
    /// sees this passive there (see [`ClassInfo::overrides`]).
    #[serde(skip)]
    pub class_only: Option<String>,
}

/// One option of a "choose one" node.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Variant {
    /// `skillOverrides` key of the passive this option grants.
    #[serde(default, deserialize_with = "node_id_opt")]
    pub effect: Option<u32>,
}

/// A drawn connection; `center` is set when it follows an orbit (an arc).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeEdge {
    pub from: u32,
    pub to: u32,
    pub center: Option<(f64, f64)>,
}

#[derive(Deserialize)]
struct RawEdge {
    #[serde(default)]
    from: Value,
    #[serde(default)]
    to: Value,
    #[serde(default, rename = "orbitX")]
    orbit_x: Option<f64>,
    #[serde(default, rename = "orbitY")]
    orbit_y: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UnlockConstraint {
    #[serde(default)]
    pub ascendancy: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ClassInfo {
    #[serde(default, deserialize_with = "null_as_empty")]
    pub name: String,
    #[serde(default)]
    pub base_str: u32,
    #[serde(default)]
    pub base_dex: u32,
    #[serde(default)]
    pub base_int: u32,
    #[serde(default)]
    pub ascendancies: Vec<AscendancyInfo>,
    /// Passives near the start that this class sees in place of the node's
    /// default one (a Duelist's Attack Damage on the Mercenary's Projectile
    /// Damage): base node id → `skillOverrides` key. The game still logs and
    /// plans these by the base node's id.
    #[serde(default, rename = "overridePairs", deserialize_with = "override_pairs")]
    pub overrides: HashMap<u32, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AscendancyInfo {
    /// GGG id the Build Planner stores, e.g. `Huntress1`.
    #[serde(default, deserialize_with = "null_as_empty")]
    pub id: String,
    /// Empty for ascendancies not in the game yet.
    #[serde(default, deserialize_with = "null_as_empty")]
    pub name: String,
    /// Alternate ascendancies (`Witch3b`, Abyssal Lich) reuse another
    /// ascendancy's nodes: base node id → `skillOverrides` key.
    #[serde(default, rename = "overridePairs", deserialize_with = "override_pairs")]
    pub overrides: HashMap<u32, String>,
}

fn override_pairs<'de, D: serde::Deserializer<'de>>(d: D) -> Result<HashMap<u32, String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::Object(map)) => map
            .into_iter()
            .filter_map(|(k, v)| {
                let to = match v {
                    Value::String(s) => s,
                    Value::Number(n) => n.to_string(),
                    _ => return None,
                };
                Some((k.parse().ok()?, to))
            })
            .collect(),
        _ => HashMap::new(),
    })
}

fn as_node_id(v: &Value) -> Option<u32> {
    match v {
        Value::String(s) => s.parse().ok(),
        Value::Number(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()),
        _ => None,
    }
}

fn node_ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<u32>, D::Error> {
    Ok(Vec::<Value>::deserialize(d)?.iter().filter_map(as_node_id).collect())
}

fn node_id_opt<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?.as_ref().and_then(as_node_id))
}

fn null_as_empty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

#[derive(Deserialize)]
struct RawExport {
    nodes: HashMap<String, TreeNode>,
    #[serde(default)]
    classes: Vec<ClassInfo>,
    #[serde(default, rename = "skillOverrides")]
    skill_overrides: HashMap<String, TreeNode>,
    #[serde(default)]
    edges: Vec<RawEdge>,
}

#[derive(Debug, Clone, Default)]
pub struct PassiveTree {
    nodes: HashMap<u32, TreeNode>,
    /// Undirected links (`out` ∪ `in`).
    links: HashMap<u32, Vec<u32>>,
    classes: Vec<ClassInfo>,
    skill_overrides: HashMap<String, TreeNode>,
    /// Passive id (what the game logs and planner files store) → node.
    by_id: HashMap<String, u32>,
    edges: Vec<TreeEdge>,
    /// (class index, node) → the node as that class sees it: the base node
    /// (id, flags, links) with the class passive's name and stats.
    class_nodes: HashMap<(usize, u32), TreeNode>,
}

/// Why a target passive couldn't be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Miss {
    /// Reachable, but needs this many points and fewer are left.
    TooFar { cost: u32, left: u32 },
    Unreachable,
}

impl PassiveTree {
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let raw: RawExport = serde_json::from_str(text)?;
        let nodes: HashMap<u32, TreeNode> = raw
            .nodes
            .into_iter()
            .filter_map(|(key, node)| key.parse().ok().map(|k| (k, node)))
            .collect();
        let mut links: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&id, node) in &nodes {
            for &other in node.out.iter().chain(&node.inbound) {
                if other != id && nodes.contains_key(&other) {
                    links.entry(id).or_default().push(other);
                    links.entry(other).or_default().push(id);
                }
            }
        }
        for list in links.values_mut() {
            list.sort_unstable();
            list.dedup();
        }
        let mut by_id: HashMap<String, u32> = nodes
            .iter()
            .filter(|(_, n)| !n.id.is_empty())
            .map(|(&k, n)| (n.id.clone(), k))
            .collect();
        // Alternate-ascendancy passives (Abyssal Lich) sit on base nodes.
        for asc in raw.classes.iter().flat_map(|c| &c.ascendancies) {
            for (&base, key) in &asc.overrides {
                if let Some(o) = raw.skill_overrides.get(key).filter(|o| !o.id.is_empty()) {
                    by_id.entry(o.id.clone()).or_insert(base);
                }
            }
        }
        // A "choose one" node's options are taken through the node itself.
        for (&parent, node) in &nodes {
            for o in node.variants.iter().filter_map(|v| raw.skill_overrides.get(&v.effect?.to_string())) {
                if !o.id.is_empty() {
                    by_id.entry(o.id.clone()).or_insert(parent);
                }
            }
        }
        let mut class_nodes = HashMap::new();
        for (index, class) in raw.classes.iter().enumerate() {
            for (&base, key) in &class.overrides {
                let (Some(node), Some(o)) = (nodes.get(&base), raw.skill_overrides.get(key)) else { continue };
                if !o.id.is_empty() {
                    by_id.entry(o.id.clone()).or_insert(base);
                }
                let mut shown = node.clone();
                shown.name = o.name.clone();
                shown.stats = o.stats.clone();
                shown.class_only = Some(class.name.clone());
                class_nodes.insert((index, base), shown);
            }
        }
        let edges = raw
            .edges
            .iter()
            .filter_map(|e| {
                let (from, to) = (as_node_id(&e.from)?, as_node_id(&e.to)?);
                (nodes.contains_key(&from) && nodes.contains_key(&to)).then_some(TreeEdge {
                    from,
                    to,
                    center: e.orbit_x.zip(e.orbit_y),
                })
            })
            .collect();
        Ok(Self {
            nodes,
            links,
            classes: raw.classes,
            skill_overrides: raw.skill_overrides,
            by_id,
            edges,
            class_nodes,
        })
    }

    /// The node for a passive id such as `projectiles15`.
    pub fn node_by_id(&self, id: &str) -> Option<u32> {
        self.by_id.get(id).copied()
    }

    /// The class whose ascendancy has this id (`Huntress2` → Huntress).
    pub fn class_of_ascendancy(&self, ascendancy_id: &str) -> Option<(&ClassInfo, &AscendancyInfo)> {
        self.classes
            .iter()
            .find_map(|c| c.ascendancies.iter().find(|a| a.id == ascendancy_id).map(|a| (c, a)))
    }

    fn ascendancy_info(&self, ascendancy_id: &str) -> Option<&AscendancyInfo> {
        self.classes.iter().flat_map(|c| &c.ascendancies).find(|a| a.id == ascendancy_id)
    }

    /// The ascendancy whose nodes `ascendancy_id` uses: itself, or for an
    /// alternate one with no nodes of its own (`Witch3b`) the base (`Witch3`).
    pub fn ascendancy_tree_id(&self, ascendancy_id: &str) -> String {
        if self.nodes.values().any(|n| n.ascendancy_id.as_deref() == Some(ascendancy_id)) {
            return ascendancy_id.to_owned();
        }
        ascendancy_id.trim_end_matches(|c: char| c.is_ascii_lowercase()).to_owned()
    }

    /// The passive a node is for this ascendancy: its alternate-ascendancy
    /// replacement if there is one, else the node as the ascendancy's class
    /// sees it.
    pub fn node_for(&self, skill: u32, ascendancy_id: Option<&str>) -> Option<&TreeNode> {
        self.node_as(skill, None, ascendancy_id)
    }

    /// [`Self::node_for`] for a character whose class is known (by name) even
    /// before it has an ascendancy. Classes that share a start see different
    /// passives on the nodes around it.
    pub fn node_as(&self, skill: u32, class: Option<&str>, ascendancy_id: Option<&str>) -> Option<&TreeNode> {
        let replaced = ascendancy_id
            .and_then(|a| self.ascendancy_info(a))
            .and_then(|a| a.overrides.get(&skill))
            .and_then(|key| self.skill_overrides.get(key));
        if replaced.is_some() {
            return replaced;
        }
        let index = ascendancy_id
            .and_then(|a| self.classes.iter().position(|c| c.ascendancies.iter().any(|x| x.id == a)))
            .or_else(|| class.and_then(|c| self.class(c)).map(|(i, _)| i));
        index
            .and_then(|i| self.class_nodes.get(&(i, skill)))
            .or_else(|| self.node(skill))
    }

    /// The nodes `class` sees as its own passives (node, the passive shown);
    /// empty for classes without any.
    pub fn class_passives(&self, class: &str) -> Vec<(u32, &TreeNode)> {
        let Some((index, _)) = self.class(class) else { return Vec::new() };
        self.class_nodes
            .iter()
            .filter(|((i, _), _)| *i == index)
            .map(|((_, skill), n)| (*skill, n))
            .collect()
    }

    /// The options of a "choose one" node; empty for every other node.
    pub fn variants_of(&self, skill: u32) -> impl Iterator<Item = &TreeNode> {
        self.node(skill)
            .into_iter()
            .flat_map(|n| &n.variants)
            .filter_map(|v| self.skill_overrides.get(&v.effect?.to_string()))
    }

    pub fn classes(&self) -> &[ClassInfo] {
        &self.classes
    }

    /// A class by name, case-insensitive (`Huntress`).
    pub fn class(&self, name: &str) -> Option<(usize, &ClassInfo)> {
        self.classes
            .iter()
            .enumerate()
            .find(|(_, c)| c.name.eq_ignore_ascii_case(name.trim()))
    }

    /// The class's start node (classes share starts in pairs).
    pub fn class_start(&self, class: &str) -> Option<u32> {
        let (index, _) = self.class(class)?;
        self.nodes
            .iter()
            .find(|(_, n)| {
                n.class_start_index
                    .as_ref()
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|v| v.as_u64() == Some(index as u64)))
            })
            .map(|(&id, _)| id)
    }

    /// A released ascendancy of `class` by name or id (`Amazon`, `Huntress1`).
    pub fn ascendancy(&self, class: &str, name: &str) -> Option<&AscendancyInfo> {
        let name = name.trim();
        self.class(class)?
            .1
            .ascendancies
            .iter()
            .filter(|a| !a.name.is_empty())
            .find(|a| a.name.eq_ignore_ascii_case(name) || a.id.eq_ignore_ascii_case(name))
    }

    pub fn ascendancy_start(&self, ascendancy_id: &str) -> Option<u32> {
        let tree_id = self.ascendancy_tree_id(ascendancy_id);
        self.nodes
            .iter()
            .find(|(_, n)| n.is_ascendancy_start && n.ascendancy_id.as_deref() == Some(tree_id.as_str()))
            .map(|(&id, _)| id)
    }

    /// Nodes named exactly `name` (case-insensitive) in the main tree, or in
    /// one ascendancy when `ascendancy` is set. Notables and keystones first.
    /// The name of a "choose one" node's option finds that node.
    pub fn nodes_named(&self, name: &str, ascendancy: Option<&str>) -> Vec<u32> {
        self.nodes_named_as(name, None, ascendancy)
    }

    /// [`Self::nodes_named`] with names as `class` sees them: near its start
    /// a class has its own passives, and the other class's names there find
    /// nothing.
    pub fn nodes_named_as(&self, name: &str, class: Option<&str>, ascendancy: Option<&str>) -> Vec<u32> {
        let name = name.trim();
        let tree_id = ascendancy.map(|a| self.ascendancy_tree_id(a));
        let mut found: Vec<(u32, &TreeNode)> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.ascendancy_id.as_deref() == tree_id.as_deref())
            .filter_map(|(&id, n)| {
                // Match the passive as this ascendancy sees it (alternate
                // ascendancies rename some nodes); keep the base node's flags.
                let shown = if ascendancy.is_some() { self.node_for(id, ascendancy)? } else { self.node_as(id, class, None)? };
                // Trimmed: a few 1.0 names carry a trailing space ("Shuriken ").
                let named = shown.name.trim().eq_ignore_ascii_case(name)
                    || self.variants_of(id).any(|o| o.name.trim().eq_ignore_ascii_case(name));
                (!shown.id.is_empty() && named).then_some((id, n))
            })
            .collect();
        found.sort_by_key(|(id, n)| (!n.is_keystone, !n.is_notable, *id));
        found.into_iter().map(|(id, _)| id).collect()
    }

    /// Shortest path (fewest new nodes) from any node in `allocated` to
    /// `target`, through nodes `usable` allows. Returns the new nodes,
    /// ending with `target`.
    pub fn path_from(&self, allocated: &HashSet<u32>, target: u32, usable: &dyn Fn(u32, &TreeNode) -> bool) -> Option<Vec<u32>> {
        if allocated.contains(&target) {
            return Some(Vec::new());
        }
        let mut prev: HashMap<u32, u32> = HashMap::new();
        let mut queue: VecDeque<u32> = allocated.iter().copied().collect();
        let mut seen: HashSet<u32> = allocated.clone();
        while let Some(at) = queue.pop_front() {
            for &next in self.links.get(&at).map(Vec::as_slice).unwrap_or_default() {
                if seen.contains(&next) || !self.nodes.get(&next).is_some_and(|n| usable(next, n)) {
                    continue;
                }
                seen.insert(next);
                prev.insert(next, at);
                if next == target {
                    let mut path = vec![target];
                    let mut cur = target;
                    while let Some(&p) = prev.get(&cur) {
                        if allocated.contains(&p) {
                            break;
                        }
                        path.push(p);
                        cur = p;
                    }
                    path.reverse();
                    return Some(path);
                }
                // Choice options are dead ends: never walk through one.
                if !self.nodes[&next].is_choice_option {
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// Allocates `target` (and the path to it) if it fits in `left` points,
    /// counting points with `cost`. Returns the points spent.
    pub fn allocate(
        &self,
        allocated: &mut Vec<u32>,
        target: u32,
        left: u32,
        usable: &dyn Fn(u32, &TreeNode) -> bool,
        cost: &dyn Fn(u32) -> bool,
    ) -> Result<u32, Miss> {
        let set: HashSet<u32> = allocated.iter().copied().collect();
        // Only one option per "choose one" parent.
        if let Some(parent) = self.node(target).and_then(|n| n.choice_parent) {
            if allocated.iter().any(|&a| a != target && self.node(a).is_some_and(|n| n.choice_parent == Some(parent))) {
                return Err(Miss::Unreachable);
            }
        }
        let path = self.path_from(&set, target, usable).ok_or(Miss::Unreachable)?;
        let spent = path.iter().filter(|&&n| cost(n)).count() as u32;
        if spent > left {
            return Err(Miss::TooFar { cost: spent, left });
        }
        allocated.extend(path);
        Ok(spent)
    }

    /// Every connection as drawn on the tree (straight or along an orbit).
    pub fn edges(&self) -> &[TreeEdge] {
        &self.edges
    }

    /// Every node, keyed by skill id.
    pub fn nodes(&self) -> impl Iterator<Item = (u32, &TreeNode)> {
        self.nodes.iter().map(|(&k, n)| (k, n))
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, skill: u32) -> Option<&TreeNode> {
        self.nodes.get(&skill)
    }

    /// Costs a regular passive point: not an ascendancy node, not a class
    /// start, not free. Unknown ids (another tree version) count as points.
    pub fn is_main_point(&self, skill: u32) -> bool {
        self.node(skill).map_or(true, |n| {
            n.ascendancy_id.is_none() && n.class_start_index.is_none() && !n.is_free
        })
    }

    /// Costs an ascendancy point.
    pub fn is_ascendancy_point(&self, skill: u32) -> bool {
        self.node(skill)
            .is_some_and(|n| n.ascendancy_id.is_some() && !n.is_ascendancy_start)
    }

    /// Passives whose name or stat text contains every word of `query`;
    /// keystones and notables first. Passives only one class sees are
    /// included, marked by [`TreeNode::class_only`].
    pub fn find_passives(&self, query: &str, limit: usize) -> Vec<&TreeNode> {
        self.find_passives_as(query, None, limit)
    }

    /// [`Self::find_passives`] over the tree as `class` sees it: its own
    /// passives near the start, and not the ones they replace.
    pub fn find_passives_as(&self, query: &str, class: Option<&str>, limit: usize) -> Vec<&TreeNode> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let options = self.nodes.keys().flat_map(|&id| self.variants_of(id));
        let class = class.and_then(|c| self.class(c)).map(|(i, _)| i);
        let own = self.class_nodes.iter().filter(|((i, _), _)| class.map_or(true, |c| c == *i)).map(|(_, n)| n);
        let mut found: Vec<&TreeNode> = self
            .nodes
            .iter()
            .filter(|(skill, _)| !class.is_some_and(|c| self.class_nodes.contains_key(&(c, **skill))))
            .map(|(_, n)| n)
            .chain(options)
            .chain(own)
            .filter(|n| !n.id.is_empty() && !n.name.is_empty())
            .filter(|n| {
                let hay = format!("{} {}", n.name, n.stats.join(" ")).to_lowercase();
                words.iter().all(|w| hay.contains(w.as_str()))
            })
            .collect();
        found.sort_by_key(|n| (!n.is_keystone, !n.is_notable, n.ascendancy_id.is_some(), n.name.clone()));
        found.dedup_by(|a, b| a.name == b.name && a.stats == b.stats && a.class_only == b.class_only);
        found.into_iter().take(limit).collect()
    }

    /// Belongs in a Build Planner passive list (class and ascendancy start
    /// nodes are implicit in game).
    pub fn is_plannable(&self, skill: u32) -> bool {
        self.node(skill)
            .is_some_and(|n| !n.id.is_empty() && n.class_start_index.is_none() && !n.is_ascendancy_start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"tree":"Default","nodes":{
        "4":{"id":"lightning14","skill":4,"name":"Shock Chance"},
        "16":{"id":"AscendancyRanger3Small6","skill":16,"name":"Life Flask Charges","ascendancyId":"Ranger3"},
        "74":{"id":"AscendancyMonk3Start","skill":74,"name":"Acolyte of Chayula","ascendancyId":"Monk3","isAscendancyStart":true},
        "100":{"id":"ranger_start","skill":100,"name":"Ranger","classStartIndex":2},
        "41311":{"id":null,"skill":41311,"name":""},
        "root":{"out":["4"]}
    }}"#;

    #[test]
    fn classifies_nodes_like_the_export() {
        let t = PassiveTree::from_json(SAMPLE).unwrap();
        assert_eq!(t.len(), 5);
        assert!(!t.is_plannable(41311), "null-id nodes are skipped");
        assert_eq!(t.node(4).unwrap().id, "lightning14");
        assert!(t.is_main_point(4) && !t.is_main_point(16) && !t.is_main_point(74) && !t.is_main_point(100));
        assert!(t.is_ascendancy_point(16) && !t.is_ascendancy_point(74));
        assert!(t.is_plannable(4) && t.is_plannable(16) && !t.is_plannable(74) && !t.is_plannable(100));
        assert!(t.is_main_point(99_999));
    }

    // Two classes' starts S (class 0) and T (class 1); S—a—b—N, T—c—b; the
    // ascendancy X starts at AS—x1—XN. Ids: S=1 a=2 b=3 N=4 T=5 c=6 AS=7 x1=8 XN=9.
    const PATHS: &str = r#"{"classes":[{"name":"Alpha","ascendancies":[{"id":"Alpha1","name":"Xer"},{"id":"Alpha2","name":""}]},{"name":"Beta"}],
      "nodes":{
        "1":{"id":"s","skill":1,"name":"ALPHA","classStartIndex":[0],"out":["2"]},
        "2":{"id":"a","skill":2,"name":"Small","out":["3"]},
        "3":{"id":"b","skill":3,"name":"Small","out":["4"],"in":["6"]},
        "4":{"id":"n","skill":4,"name":"Big Notable","isNotable":true},
        "5":{"id":"t","skill":5,"name":"BETA","classStartIndex":[1],"out":["6"]},
        "6":{"id":"c","skill":6,"name":"Small"},
        "7":{"id":"as","skill":7,"name":"Xer","ascendancyId":"Alpha1","isAscendancyStart":true,"out":["8"]},
        "8":{"id":"x1","skill":8,"name":"Asc Small","ascendancyId":"Alpha1","out":["9"]},
        "9":{"id":"xn","skill":9,"name":"Asc Notable","ascendancyId":"Alpha1","isNotable":true}
      }}"#;

    #[test]
    fn a_choice_nodes_options_resolve_to_the_node() {
        // The 1.0 export: the choice node lists its options, which live in skillOverrides.
        let t = PassiveTree::from_json(
            r#"{"classes":[{"name":"Alpha","ascendancies":[{"id":"Alpha1","name":"Xer"}]}],
            "nodes":{
              "7":{"id":"as","skill":7,"name":"Xer","ascendancyId":"Alpha1","isAscendancyStart":true,"out":["8"]},
              "8":{"id":"choice","skill":8,"name":"Pick a Range","ascendancyId":"Alpha1","isNotable":true,
                   "isMultipleChoiceVariant":true,"variantEffects":[{"effect":20,"stats":["far"]},{"effect":21,"stats":["near"]}]}
            },
            "skillOverrides":{
              "20":{"id":"far","skill":20,"name":"Far Shot","ascendancyId":"Alpha1","stats":["more damage far away"]},
              "21":{"id":"near","skill":21,"name":"Point Blank","ascendancyId":"Alpha1","stats":["more damage up close"]}
            }}"#,
        )
        .unwrap();
        assert_eq!(t.nodes_named("far shot", Some("Alpha1")), vec![8]);
        assert_eq!(t.nodes_named("Pick a Range", Some("Alpha1")), vec![8]);
        assert!(t.nodes_named("Far Shot", None).is_empty(), "not a main-tree passive");
        assert_eq!(t.node_by_id("near"), Some(8));
        assert_eq!(t.variants_of(8).map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Far Shot", "Point Blank"]);
        assert_eq!(t.find_passives("point blank", 5).first().map(|n| n.name.as_str()), Some("Point Blank"));
    }

    #[test]
    fn classes_sharing_a_start_see_their_own_passives() {
        // The 1.0 export: Alpha and Beta share a start; the nodes around it
        // carry Beta's passives, and Alpha's are class-level overrides.
        let t = PassiveTree::from_json(
            r#"{"classes":[
              {"name":"Alpha","ascendancies":[{"id":"Alpha1","name":"Xer"}],"overridePairs":{"2":30,"3":31}},
              {"name":"Beta","ascendancies":[{"id":"Beta1","name":"Yer"}],"overridePairs":{"2":40}},
              {"name":"Gamma","overridePairs":[]}],
            "nodes":{
              "1":{"id":"s","skill":1,"name":"START","classStartIndex":[0,1],"out":["2"]},
              "2":{"id":"projectiles1","skill":2,"name":"Projectile Damage","stats":["10% increased Projectile Damage"],"out":["3"]},
              "3":{"id":"shared_notable1","skill":3,"name":"Ricochet","isNotable":true,"stats":["Projectiles chain"]},
              "4":{"id":"far","skill":4,"name":"Elsewhere"}
            },
            "skillOverrides":{
              "30":{"id":"alpha_start1","skill":30,"name":"Attack Damage","stats":["10% increased Attack Damage"]},
              "31":{"id":"alpha_start2","skill":31,"name":"Armed to the Teeth","stats":["15% increased Melee Damage"]},
              "40":{"id":"beta_start1","skill":40,"name":"Projectile Damage","stats":["10% increased Projectile Damage"]}
            }}"#,
        )
        .unwrap();
        // By ascendancy or by class name; the game's id for the node stays the base one.
        let alpha = t.node_for(2, Some("Alpha1")).unwrap();
        assert_eq!((alpha.name.as_str(), alpha.id.as_str()), ("Attack Damage", "projectiles1"));
        assert_eq!(alpha.stats, ["10% increased Attack Damage"]);
        let notable = t.node_as(3, Some("alpha"), None).unwrap();
        assert_eq!(notable.name, "Armed to the Teeth");
        assert!(notable.is_notable, "keeps the node's flags");
        assert_eq!(t.node_for(2, Some("Beta1")).unwrap().name, "Projectile Damage");
        assert_eq!(t.node_as(3, Some("Beta"), None).unwrap().name, "Ricochet");
        assert_eq!(t.node_as(3, Some("Gamma"), None).unwrap().name, "Ricochet");
        assert_eq!(t.node_as(4, Some("Alpha"), None).unwrap().name, "Elsewhere");
        assert_eq!(t.node_for(3, None).unwrap().name, "Ricochet");

        assert_eq!(t.nodes_named_as("Armed to the Teeth", Some("Alpha"), None), vec![3]);
        assert!(t.nodes_named_as("Ricochet", Some("Alpha"), None).is_empty(), "not what Alpha sees");
        assert_eq!(t.nodes_named_as("Ricochet", Some("Beta"), None), vec![3]);
        assert_eq!(t.nodes_named("Ricochet", None), vec![3]);
        assert_eq!(t.node_by_id("alpha_start2"), Some(3));
        assert_eq!(t.node_by_id("shared_notable1"), Some(3));
        let found = t.find_passives("armed teeth", 5);
        assert_eq!(found.first().map(|n| (n.name.as_str(), n.id.as_str())), Some(("Armed to the Teeth", "shared_notable1")));
        assert_eq!(found[0].class_only.as_deref(), Some("Alpha"));
        assert!(t.find_passives_as("ricochet", Some("Alpha"), 5).is_empty());
        assert_eq!(t.find_passives_as("ricochet", Some("Gamma"), 5).len(), 1);
        assert_eq!(t.find_passives_as("attack damage", Some("Alpha"), 5).len(), 1);
        assert!(t.find_passives_as("attack damage", Some("Beta"), 5).is_empty());
        let mut own: Vec<(u32, &str)> = t.class_passives("alpha").into_iter().map(|(s, n)| (s, n.name.as_str())).collect();
        own.sort_unstable();
        assert_eq!(own, [(2, "Attack Damage"), (3, "Armed to the Teeth")]);
    }

    #[test]
    fn paths_respect_budgets_and_other_starts() {
        let t = PassiveTree::from_json(PATHS).unwrap();
        assert_eq!(t.class_start("alpha"), Some(1));
        assert_eq!(t.class_start("Beta"), Some(5));
        assert_eq!(t.ascendancy("Alpha", "xer").map(|a| a.id.as_str()), Some("Alpha1"));
        assert!(t.ascendancy("Alpha", "Alpha2").is_none(), "unreleased ascendancies are hidden");
        assert_eq!(t.nodes_named("big notable", None), vec![4]);

        let main = |_: u32, n: &TreeNode| n.ascendancy_id.is_none() && n.class_start_index.is_none();
        let cost = |n: u32| t.is_main_point(n);
        let mut alloc = vec![1];
        assert_eq!(t.allocate(&mut alloc, 4, 2, &main, &cost), Err(Miss::TooFar { cost: 3, left: 2 }));
        assert_eq!(t.allocate(&mut alloc, 4, 3, &main, &cost), Ok(3));
        assert_eq!(alloc, vec![1, 2, 3, 4]);
        // c hangs off b; T (another class's start) is never walked through.
        assert_eq!(t.allocate(&mut alloc, 6, 5, &main, &cost), Ok(1));
        let mut from_t = vec![5];
        assert_eq!(t.allocate(&mut from_t, 4, 9, &main, &cost), Ok(3), "T—c—b—N");

        let start = t.ascendancy_start("Alpha1").unwrap();
        let asc = |_: u32, n: &TreeNode| n.ascendancy_id.as_deref() == Some("Alpha1");
        let mut alloc = vec![start];
        assert_eq!(t.allocate(&mut alloc, 9, 2, &asc, &|n| t.is_ascendancy_point(n)), Ok(2));
        assert_eq!(t.allocate(&mut vec![1], 9, 9, &main, &cost), Err(Miss::Unreachable));
    }
}