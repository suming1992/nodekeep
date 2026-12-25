use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Sort {
    pub id: String,
    pub desc: bool,
}

pub fn toggle(order: &mut Vec<Sort>, id: &str, shift: bool, first_desc: bool) {
    let index = order.iter().position(|key| key.id == id);
    let next = match index {
        None => Some(first_desc),
        Some(i) if order[i].desc == first_desc => Some(!first_desc),
        _ => None,
    };
    if !shift && index.is_none_or(|i| i + 1 != order.len()) {
        *order = vec![Sort { id: id.into(), desc: next.unwrap_or(false) }];
    } else if let Some(i) = index {
        if let Some(desc) = next { order[i].desc = desc; } else { order.remove(i); }
    } else {
        order.push(Sort { id: id.into(), desc: first_desc });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_priority_and_cancel() {
        let mut keys = Vec::new();
        toggle(&mut keys, "seq", false, true);
        toggle(&mut keys, "time", true, false);
        toggle(&mut keys, "seq", true, true);
        assert!(!keys[0].desc);
        toggle(&mut keys, "seq", false, true);
        assert_eq!(keys.len(), 1);
        assert!(!keys[0].desc);
        toggle(&mut keys, "seq", false, true);
        assert!(keys.is_empty());
    }
}
