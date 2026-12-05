//! Simple CSV reader: comma separated, header row, no quoted fields.

/// One data row with its 1-based line number in the file.
pub struct Row {
    pub line: usize,
    pub fields: Vec<String>,
}

/// A parsed file: the header names and the data rows.
pub struct Table {
    pub file: String,
    pub header_line: usize,
    pub header: Vec<String>,
    pub rows: Vec<Row>,
}

impl Table {
    /// Return the index of a named column, or an input error.
    pub fn col(&self, name: &str) -> Result<usize, String> {
        for (i, h) in self.header.iter().enumerate() {
            if h.as_str() == name {
                return Ok(i);
            }
        }
        Err(format!(
            "{}:{}: missing column '{}'",
            self.file, self.header_line, name
        ))
    }
}

/// Parse CSV text. Skip blank lines and lines that start with '#'.
pub fn parse(text: &str, file: &str) -> Result<Table, String> {
    let mut header: Vec<String> = Vec::new();
    let mut header_line: usize = 0;
    let mut rows: Vec<Row> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.contains('"') {
            return Err(format!(
                "{}:{}: quoted fields are not supported",
                file, line_no
            ));
        }
        let fields: Vec<String> = line.split(',').map(|f| f.trim().to_string()).collect();
        if header_line == 0 {
            header = fields;
            header_line = line_no;
        } else {
            if fields.len() != header.len() {
                return Err(format!(
                    "{}:{}: expected {} fields, found {} (a comma inside a field is not allowed)",
                    file,
                    line_no,
                    header.len(),
                    fields.len()
                ));
            }
            rows.push(Row {
                line: line_no,
                fields,
            });
        }
    }
    if header_line == 0 {
        return Err(format!("{}:1: missing header row", file));
    }
    Ok(Table {
        file: file.to_string(),
        header_line,
        header,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_header() {
        let t = parse("a,b\n1,2\n", "t.csv").unwrap();
        assert_eq!(t.header, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0].line, 2);
        assert_eq!(t.col("b").unwrap(), 1);
        assert!(t.col("c").is_err());
    }

    #[test]
    fn csv_comment_line_skipped() {
        let t = parse("# note\na,b\n# skip me\n1,2\n", "t.csv").unwrap();
        assert_eq!(t.header_line, 2);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0].line, 4);
    }

    #[test]
    fn csv_trim() {
        let t = parse(" a , b \r\n 1 ,2 \r\n", "t.csv").unwrap();
        assert_eq!(t.header, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(t.rows[0].fields, vec!["1".to_string(), "2".to_string()]);
    }

    #[test]
    fn csv_quoted_field_rejected() {
        let r = parse("a,b\n\"1\",2\n", "t.csv");
        match r {
            Ok(_) => panic!("quoted field must be rejected"),
            Err(e) => assert!(e.starts_with("t.csv:2:"), "{}", e),
        }
    }
}
