mod compilation;
mod operators;

use crate::cube_bridge::base_query_options::{
    FilterItem as NativeFilterItem, FilterValue, MaskedMemberItem,
};
use crate::planner::filter::{BaseFilter, FilterItem};
use crate::planner::query_tools::QueryTools;
use crate::planner::{Compiler, MemberSymbol};
use crate::test_fixtures::cube_bridge::MockSchema;
use crate::test_fixtures::test_utils::TestContext;
use std::cell::RefMut;
use std::rc::Rc;

/// A compiled fixture model with the query tools filters are built against.
pub struct Model {
    ctx: TestContext,
}

impl Model {
    /// Compiles `contract/filters/<fixture>.yaml`.
    pub fn new(fixture: &str) -> Self {
        Self {
            ctx: TestContext::new(schema(fixture)).unwrap(),
        }
    }

    /// The fixture compiled for a query that masks `members`, each with an
    /// optional request-shaped mask filter.
    pub fn with_masks(fixture: &str, members: &[(&str, Option<&str>)]) -> Self {
        let items = members
            .iter()
            .map(|(member, filter)| MaskedMemberItem {
                member: member.to_string(),
                filter: filter.map(item),
            })
            .collect();
        Self {
            ctx: TestContext::new_with_masked_member_items(schema(fixture), items).unwrap(),
        }
    }

    pub fn query_tools(&self) -> Rc<QueryTools> {
        self.ctx.query_tools().query_tools().clone()
    }

    pub fn compiler(&self) -> RefMut<'_, Compiler> {
        self.ctx.query_tools().compiler().borrow_mut()
    }

    /// A dimension (with an optional granularity suffix), measure or segment.
    pub fn member(&self, path: &str) -> Rc<MemberSymbol> {
        self.compiler()
            .add_auto_resolved_member_evaluator(path.to_string())
            .unwrap_or_else(|e| panic!("{path} does not compile: {}", e.message))
    }

    pub fn mask_filter(&self, member: &str) -> Option<FilterItem> {
        self.ctx.query_tools().member_mask_filter(member)
    }
}

fn schema(fixture: &str) -> MockSchema {
    MockSchema::from_yaml_file(&format!("contract/filters/{fixture}.yaml"))
}

/// A request filter item from its JSON form, as the API delivers it.
pub fn item(json: &str) -> NativeFilterItem {
    serde_json::from_str(json).unwrap_or_else(|e| panic!("bad filter item {json}: {e}"))
}

pub fn value(value: &FilterValue) -> String {
    match value {
        FilterValue::Str(s) => format!("{s:?}"),
        FilterValue::Num(n) => n.to_string(),
        FilterValue::Bool(b) => b.to_string(),
        FilterValue::Null => "null".to_string(),
    }
}

pub fn values(values: &[FilterValue]) -> String {
    format!(
        "[{}]",
        values.iter().map(value).collect::<Vec<_>>().join(", ")
    )
}

/// A leaf as `Variant("member") Operator [values]`, the member as given. A
/// time dimension also shows its granularity and, when it carries one, its
/// date range as `{from..to}`: its name alone reads `_day` without a
/// granularity too.
pub fn leaf(filter: &BaseFilter) -> String {
    let member = filter.raw_member_evaluator();
    let time_dimension = match member.as_time_dimension() {
        Ok(td) => {
            let granularity = match td.granularity() {
                Some(granularity) => format!("[{granularity}]"),
                None => "[no granularity]".to_string(),
            };
            let date_range = match td.date_range_vec() {
                Some(range) => format!("{{{}}}", range.join("..")),
                None => String::new(),
            };
            format!("{granularity}{date_range}")
        }
        Err(_) => String::new(),
    };
    format!(
        "{member:?}{time_dimension} {:?} {}",
        filter.filter_operator(),
        values(filter.values())
    )
}

/// A filter tree as `AND(..; ..)` / `OR(..; ..)` over leaves and segments.
pub fn tree(item: &FilterItem) -> String {
    match item {
        FilterItem::Item(filter) => leaf(filter),
        FilterItem::Segment(segment) => {
            format!("Segment({:?})", segment.member_evaluator().full_name())
        }
        FilterItem::Group(group) => format!(
            "{}({})",
            group.operator,
            group.items.iter().map(tree).collect::<Vec<_>>().join("; ")
        ),
    }
}
