use std::fmt;

use time::OffsetDateTime;

use crate::Cents;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn value(&self) -> &str {
                &self.0
            }
        }

        // Mirrors Kotlin's value-class toString, which the bot's log lines print.
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}(value={})", stringify!($name), self.0)
            }
        }
    };
}

id_type!(MemberId);
id_type!(GroupId);
id_type!(ExpenseId);
id_type!(SettlementId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: MemberId,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub default_currency: String,
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitType {
    Equal,
    Exact,
    Shares,
}

impl SplitType {
    pub fn name(self) -> &'static str {
        match self {
            SplitType::Equal => "EQUAL",
            SplitType::Exact => "EXACT",
            SplitType::Shares => "SHARES",
        }
    }

    pub fn from_name(name: &str) -> Option<SplitType> {
        match name {
            "EQUAL" => Some(SplitType::Equal),
            "EXACT" => Some(SplitType::Exact),
            "SHARES" => Some(SplitType::Shares),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpenseShare {
    pub member_id: MemberId,
    pub share_amount: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expense {
    pub id: ExpenseId,
    pub group_id: GroupId,
    pub currency: String,
    pub description: String,
    pub amount: Cents,
    pub payer_id: MemberId,
    pub split_type: SplitType,
    pub created_by: MemberId,
    pub created_at: OffsetDateTime,
    pub shares: Vec<ExpenseShare>,
    pub deleted_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settlement {
    pub id: SettlementId,
    pub group_id: GroupId,
    pub currency: String,
    pub from_member_id: MemberId,
    pub to_member_id: MemberId,
    pub amount: Cents,
    pub created_by: MemberId,
    pub created_at: OffsetDateTime,
    pub deleted_at: Option<OffsetDateTime>,
}
