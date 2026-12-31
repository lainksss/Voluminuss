#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Percent(u8);

impl Percent {
    pub fn bounded(value: i32) -> Self {
        Self(value.clamp(0, 100) as u8)
    }
    pub fn scalar(&self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Change {
    Volume(Percent),
    Mute(bool),
}

pub fn parse(input: &str) -> Option<(usize, Change)> {
    let mut parts = input.split_whitespace();
    let index = parts.next()?.parse().ok()?;
    let change = match parts.next()? {
        "mute" => Change::Mute(true),
        "unmute" => Change::Mute(false),
        value => Change::Volume(Percent(value.parse::<u8>().ok().filter(|v| *v <= 100)?)),
    };
    parts.next().is_none().then_some((index, change))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_changes() {
        for input in ["", "0 -1", "2 101", "1 mute 50", "a 30", "1 256"] {
            assert_eq!(parse(input), None);
        }
    }
    #[test]
    fn zero_is_independent_of_mute() {
        assert_eq!(parse("1 0"), Some((1, Change::Volume(Percent(0)))));
        assert_eq!(parse("1 mute"), Some((1, Change::Mute(true))));
        assert_eq!(parse("0 unmute"), Some((0, Change::Mute(false))));
        assert_eq!(parse("2 100"), Some((2, Change::Volume(Percent(100)))));
    }
}
