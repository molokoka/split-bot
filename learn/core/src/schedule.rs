use time::{Date, Duration};

pub const MAX_NEW_CARDS_PER_DAY: usize = 5;

const STEP_DAYS: [i64; 5] = [1, 3, 7, 16, 35];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step(u8);

impl Step {
    pub const FIRST: Step = Step(0);
    pub const LAST: Step = Step(STEP_DAYS.len() as u8 - 1);

    pub fn from_index(index: u8) -> Option<Step> {
        (index <= Self::LAST.0).then_some(Step(index))
    }

    pub fn index(self) -> u8 {
        self.0
    }

    pub fn days(self) -> i64 {
        STEP_DAYS[usize::from(self.0)]
    }

    fn forward(self, steps: u8) -> Step {
        Step(self.0 + steps).min(Self::LAST)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Again,
    Good,
    Easy,
}

impl Grade {
    pub fn name(self) -> &'static str {
        match self {
            Grade::Again => "again",
            Grade::Good => "good",
            Grade::Easy => "easy",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Again, Self::Good, Self::Easy]
            .into_iter()
            .find(|it| it.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub step: Step,
    pub due_day: Date,
}

impl Placement {
    fn after_review(step: Step, today: Date) -> Placement {
        Placement {
            step,
            due_day: today + Duration::days(step.days()),
        }
    }
}

pub fn place_new_card(today: Date) -> Placement {
    Placement {
        step: Step::FIRST,
        due_day: today,
    }
}

pub fn review(step: Step, grade: Grade, today: Date) -> Placement {
    let next = match grade {
        Grade::Again => Step::FIRST,
        Grade::Good => step.forward(1),
        Grade::Easy => step.forward(2),
    };
    Placement::after_review(next, today)
}

pub fn new_cards_allowed(created_today: usize) -> usize {
    MAX_NEW_CARDS_PER_DAY.saturating_sub(created_today)
}
