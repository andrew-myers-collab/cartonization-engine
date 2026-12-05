//! Do-not-mix groups: classes that must not share a carton go to different groups.

/// True when a rule pair forbids classes a and b in one carton (rules are symmetric).
pub fn conflicts(a: &str, b: &str, rules: &[(String, String)]) -> bool {
    for r in rules {
        if (r.0 == a && r.1 == b) || (r.0 == b && r.1 == a) {
            return true;
        }
    }
    false
}

/// Sort the distinct classes by name. Put each class in the first group with
/// no rule pair against any class in it; else make a new group.
pub fn mix_groups(classes: &[String], rules: &[(String, String)]) -> Vec<Vec<String>> {
    let mut sorted: Vec<String> = classes.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut groups: Vec<Vec<String>> = Vec::new();
    for c in sorted {
        let mut home: Option<usize> = None;
        for (gi, g) in groups.iter().enumerate() {
            let mut ok = true;
            for other in g {
                if conflicts(&c, other, rules) {
                    ok = false;
                    break;
                }
            }
            if ok {
                home = Some(gi);
                break;
            }
        }
        match home {
            Some(gi) => groups[gi].push(c),
            None => groups.push(vec![c]),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn mix_groups_chain_of_three_classes() {
        let rules = vec![
            ("A".to_string(), "B".to_string()),
            ("C".to_string(), "B".to_string()),
        ];
        let g = mix_groups(&s(&["C", "B", "A", "B"]), &rules);
        assert_eq!(g, vec![s(&["A", "C"]), s(&["B"])]);
    }

    #[test]
    fn mix_no_rules_gives_one_group() {
        let g = mix_groups(&s(&["FOOD", "NONE", "LIQUID"]), &[]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0], s(&["FOOD", "LIQUID", "NONE"]));
    }
}
