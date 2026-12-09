// Охоронні вузли периметра «ТехНови» (ЛР6): стани, переходи між ними й показники сенсорів.

use std::mem;

/// Найвищий рівень тривоги.
pub const MAX_ALERT: u8 = 100;
/// На скільки один виклик `escalate` підвищує тривогу.
pub const ALERT_STEP: u8 = 20;
/// Показник сенсора, старший за стільки секунд, вважається застарілим.
pub const MAX_READING_AGE: u64 = 60;

/// Стан вузла: рівно один із трьох, і кожен несе лише свої дані.
#[derive(Debug, PartialEq)]
pub enum NodeState {
    /// Вузол не веде спостереження.
    Inactive,
    /// Вузол веде спостереження з рівнем тривоги 0–100.
    Alert(u8),
    /// Вузол заблокований після вторгнення, несе код інциденту.
    Locked(String),
}

/// Один показник сенсора: нормоване значення 0.0–1.0 і час у секундах Unix.
#[derive(Debug, PartialEq)]
pub struct SensorReading {
    pub value: f64,
    pub ts: u64,
}

/// Сенсор вузла. Показника може ще не бути: сенсор щойно встановили.
#[derive(Debug, PartialEq)]
pub struct Sensor {
    pub kind: String,
    pub last: Option<SensorReading>,
}

#[derive(Debug)]
pub struct GuardNode {
    pub id: String,
    pub state: NodeState,
    /// Сенсора може не бути зовсім: старі вузли периметра без нього.
    pub sensor: Option<Sensor>,
}

/// Людський опис поточного стану вузла.
pub fn describe(node: &GuardNode) -> String {
    match &node.state {
        NodeState::Inactive => format!("Вузол {} неактивний.", node.id),
        NodeState::Alert(level) => {
            format!("Вузол {} активний, рівень тривоги {level}.", node.id)
        }
        NodeState::Locked(code) => {
            format!("Вузол {} заблокований, код інциденту {code}.", node.id)
        }
    }
}

impl GuardNode {
    /// Новий вузол неактивний і без сенсора.
    pub fn new(id: &str) -> Self {
        GuardNode {
            id: id.to_string(),
            state: NodeState::Inactive,
            sensor: None,
        }
    }

    /// Підняти тривогу: неактивний вузол стає активним, активний підвищує рівень
    /// не вище MAX_ALERT, заблокований так і лишається заблокованим.
    pub fn escalate(&mut self) {
        // mem::replace забирає старий стан у власність без .clone() коду інциденту.
        self.state = match mem::replace(&mut self.state, NodeState::Inactive) {
            NodeState::Inactive => NodeState::Alert(ALERT_STEP),
            NodeState::Alert(level) => {
                NodeState::Alert(level.saturating_add(ALERT_STEP).min(MAX_ALERT))
            }
            locked @ NodeState::Locked(_) => locked,
        };
    }

    /// Заблокувати після вторгнення. Уже заблокований вузол зберігає перший код,
    /// щоб повторна подія не стерла слід першого інциденту.
    pub fn lock(&mut self, code: String) {
        match &self.state {
            NodeState::Inactive | NodeState::Alert(_) => self.state = NodeState::Locked(code),
            NodeState::Locked(_) => {}
        }
    }

    /// Розблокувати можна лише правильним кодом інциденту. Повертає, чи вдалося.
    pub fn unlock(&mut self, code: &str) -> bool {
        match &self.state {
            NodeState::Locked(current) if current == code => {
                self.state = NodeState::Inactive;
                true
            }
            NodeState::Locked(_) | NodeState::Inactive | NodeState::Alert(_) => false,
        }
    }

    /// Підняти тривогу за свіжим показником сенсора. Рівень лише зростає, а без
    /// даних або для заблокованого вузла стан не змінюється.
    pub fn apply_sensor(&mut self, now: u64) {
        let Some(level) = sensor_alert_level(self, now) else {
            return;
        };
        self.state = match mem::replace(&mut self.state, NodeState::Inactive) {
            NodeState::Inactive if level == 0 => NodeState::Inactive,
            NodeState::Inactive => NodeState::Alert(level),
            NodeState::Alert(current) => NodeState::Alert(current.max(level)),
            locked @ NodeState::Locked(_) => locked,
        };
    }
}

/// Рівень тривоги 0–100 за показником сенсора вузла.
///
/// None, якщо даних немає на будь-якому рівні: сенсор не встановлено, показника
/// ще не було, показник застарів або прийшов «з майбутнього», значення не число.
pub fn sensor_alert_level(node: &GuardNode, now: u64) -> Option<u8> {
    let reading = node.sensor.as_ref()?.last.as_ref()?;
    // checked_sub дає None, якщо ts пізніший за now (збитий годинник сенсора).
    let age = now.checked_sub(reading.ts)?;
    if age > MAX_READING_AGE || !reading.value.is_finite() {
        return None;
    }
    let level = (reading.value.clamp(0.0, 1.0) * f64::from(MAX_ALERT)).round() as u8;
    Some(level)
}

/// Рядок для журналу: окремо називає рівень, на якому бракує даних.
pub fn describe_sensor(node: &GuardNode, now: u64) -> String {
    match &node.sensor {
        None => format!("Вузол {}: сенсор не встановлено.", node.id),
        Some(Sensor { kind, last: None }) => {
            format!("Вузол {}: сенсор {kind} ще не передав показник.", node.id)
        }
        Some(Sensor { kind, last: Some(reading) }) => match sensor_alert_level(node, now) {
            Some(level) => format!("Вузол {}: сенсор {kind}, рівень {level}.", node.id),
            None => format!(
                "Вузол {}: показник сенсора {kind} застарілий або некоректний (ts {}).",
                node.id, reading.ts
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_765_300_000;

    fn node_with(state: NodeState) -> GuardNode {
        GuardNode {
            state,
            ..GuardNode::new("N-06")
        }
    }

    fn node_with_reading(value: f64, ts: u64) -> GuardNode {
        GuardNode {
            sensor: Some(Sensor {
                kind: String::from("motion"),
                last: Some(SensorReading { value, ts }),
            }),
            ..GuardNode::new("N-06")
        }
    }

    #[test]
    fn describe_reports_state() {
        assert_eq!(describe(&GuardNode::new("N-01")), "Вузол N-01 неактивний.");
        assert_eq!(
            describe(&node_with(NodeState::Alert(40))),
            "Вузол N-06 активний, рівень тривоги 40."
        );
        assert_eq!(
            describe(&node_with(NodeState::Locked(String::from("INC-4KI1-06")))),
            "Вузол N-06 заблокований, код інциденту INC-4KI1-06."
        );
    }

    #[test]
    fn escalate_activates_and_raises_alert() {
        let mut node = GuardNode::new("N-06");
        node.escalate();
        assert_eq!(node.state, NodeState::Alert(20));
        node.escalate();
        assert_eq!(node.state, NodeState::Alert(40));
    }

    #[test]
    fn escalate_stops_at_max_alert() {
        let mut node = node_with(NodeState::Alert(90));
        node.escalate();
        assert_eq!(node.state, NodeState::Alert(MAX_ALERT));
        node.escalate();
        assert_eq!(node.state, NodeState::Alert(MAX_ALERT));
    }

    #[test]
    fn escalate_keeps_locked_node_locked() {
        let mut node = node_with(NodeState::Locked(String::from("INC-1")));
        node.escalate();
        assert_eq!(node.state, NodeState::Locked(String::from("INC-1")));
    }

    #[test]
    fn lock_works_from_inactive_and_alert() {
        let mut idle = GuardNode::new("N-01");
        idle.lock(String::from("INC-1"));
        assert_eq!(idle.state, NodeState::Locked(String::from("INC-1")));

        let mut alert = node_with(NodeState::Alert(60));
        alert.lock(String::from("INC-2"));
        assert_eq!(alert.state, NodeState::Locked(String::from("INC-2")));
    }

    #[test]
    fn lock_keeps_first_incident_code() {
        let mut node = node_with(NodeState::Locked(String::from("INC-1")));
        node.lock(String::from("INC-2"));
        assert_eq!(node.state, NodeState::Locked(String::from("INC-1")));
    }

    #[test]
    fn unlock_needs_the_right_code() {
        let mut node = node_with(NodeState::Locked(String::from("INC-1")));
        assert!(!node.unlock("INC-2"));
        assert_eq!(node.state, NodeState::Locked(String::from("INC-1")));
        assert!(node.unlock("INC-1"));
        assert_eq!(node.state, NodeState::Inactive);
    }

    #[test]
    fn unlock_does_nothing_for_unlocked_node() {
        let mut node = node_with(NodeState::Alert(40));
        assert!(!node.unlock("INC-1"));
        assert_eq!(node.state, NodeState::Alert(40));
    }

    #[test]
    fn full_incident_scenario() {
        let mut node = GuardNode::new("N-06");
        node.escalate();
        node.escalate();
        node.lock(String::from("INC-4KI1-06"));
        node.escalate();
        assert_eq!(node.state, NodeState::Locked(String::from("INC-4KI1-06")));
        assert!(node.unlock("INC-4KI1-06"));
        assert_eq!(describe(&node), "Вузол N-06 неактивний.");
    }

    #[test]
    fn no_sensor_gives_no_level() {
        let node = GuardNode::new("N-06");
        assert_eq!(sensor_alert_level(&node, NOW), None);
        assert_eq!(describe_sensor(&node, NOW), "Вузол N-06: сенсор не встановлено.");
    }

    #[test]
    fn sensor_without_reading_gives_no_level() {
        let node = GuardNode {
            sensor: Some(Sensor {
                kind: String::from("motion"),
                last: None,
            }),
            ..GuardNode::new("N-06")
        };
        assert_eq!(sensor_alert_level(&node, NOW), None);
        assert_eq!(
            describe_sensor(&node, NOW),
            "Вузол N-06: сенсор motion ще не передав показник."
        );
    }

    #[test]
    fn stale_future_and_nan_readings_are_rejected() {
        let stale = node_with_reading(0.9, NOW - MAX_READING_AGE - 1);
        let future = node_with_reading(0.9, NOW + 5);
        let nan = node_with_reading(f64::NAN, NOW);
        assert_eq!(sensor_alert_level(&stale, NOW), None);
        assert_eq!(sensor_alert_level(&future, NOW), None);
        assert_eq!(sensor_alert_level(&nan, NOW), None);
        assert!(describe_sensor(&stale, NOW).contains("застарілий або некоректний"));
    }

    #[test]
    fn fresh_reading_maps_to_level() {
        assert_eq!(sensor_alert_level(&node_with_reading(0.73, NOW - 10), NOW), Some(73));
        assert_eq!(sensor_alert_level(&node_with_reading(1.7, NOW), NOW), Some(100));
        assert_eq!(
            sensor_alert_level(&node_with_reading(0.5, NOW - MAX_READING_AGE), NOW),
            Some(50)
        );
        assert_eq!(
            describe_sensor(&node_with_reading(0.73, NOW), NOW),
            "Вузол N-06: сенсор motion, рівень 73."
        );
    }

    #[test]
    fn apply_sensor_only_raises_alert() {
        let mut node = node_with_reading(0.73, NOW);
        node.apply_sensor(NOW);
        assert_eq!(node.state, NodeState::Alert(73));

        node.sensor = Some(Sensor {
            kind: String::from("motion"),
            last: Some(SensorReading { value: 0.2, ts: NOW }),
        });
        node.apply_sensor(NOW);
        assert_eq!(node.state, NodeState::Alert(73));
    }

    #[test]
    fn apply_sensor_ignores_missing_data_and_locked_node() {
        let mut no_data = GuardNode::new("N-01");
        no_data.apply_sensor(NOW);
        assert_eq!(no_data.state, NodeState::Inactive);

        let mut locked = node_with_reading(0.9, NOW);
        locked.lock(String::from("INC-1"));
        locked.apply_sensor(NOW);
        assert_eq!(locked.state, NodeState::Locked(String::from("INC-1")));
    }
}
