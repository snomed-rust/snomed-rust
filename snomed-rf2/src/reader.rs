//! Streaming reader for RF2 files: validates the header, then yields one
//! typed record per data row.

use std::io::{self, BufRead, Read};
use std::marker::PhantomData;

use crate::error::Rf2Error;
use crate::record::Rf2Record;

/// The longest physical line accepted, line ending included. Far above any
/// RF2 row, and a bound on what one line can make the reader hold.
const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;
const MAX_LINE_BYTES_PLUS_ONE: u64 = 16 * 1024 * 1024 + 1;

/// Streams `T` records from an RF2 file.
///
/// - Validates the header row against `T::HEADER`, then
///   `T::HEADER_VARIANTS`, on construction.
/// - Accepts LF or CRLF line endings and a leading UTF-8 BOM.
/// - Skips empty lines.
/// - Reports invalid UTF-8 as an I/O error of kind `InvalidData` with the
///   physical line number. After a data-row error, iteration can continue.
/// - Refuses a line over 16 MiB with [`Rf2Error::LineTooLong`]. After that, or
///   after the underlying reader fails, nothing more is read, so skipping
///   errors always ends.
pub struct Rf2Reader<R: BufRead, T: Rf2Record> {
    reader: R,
    buffer: Vec<u8>,
    /// 1-based line number of the last line read.
    line_no: u64,
    /// Set after a failed read or an over-long line: where the next line
    /// starts is unknown.
    stopped: bool,
    /// Where each `T::HEADER` column sits in this file, if not in place.
    order: Option<&'static [usize]>,
    _marker: PhantomData<T>,
}

impl<R: BufRead, T: Rf2Record> Rf2Reader<R, T> {
    /// Reads and validates the header row.
    pub fn new(reader: R) -> Result<Self, Rf2Error> {
        let mut rows = Self {
            reader,
            buffer: Vec::new(),
            line_no: 0,
            stopped: false,
            order: None,
            _marker: PhantomData,
        };
        let (_, header) = rows.read_line()?.ok_or(Rf2Error::MissingHeader)?;
        let header = header.strip_prefix('\u{feff}').unwrap_or(header);
        let found: Vec<&str> = header.split('\t').collect();
        if found != T::HEADER {
            let Some(variant) = T::HEADER_VARIANTS.iter().find(|v| found == v.header) else {
                return Err(Rf2Error::Header {
                    expected: T::HEADER.join("\t"),
                    found: found.join("\t"),
                });
            };
            rows.order = Some(variant.order);
        }
        Ok(rows)
    }

    fn read_line(&mut self) -> Result<Option<(u64, &str)>, Rf2Error> {
        self.buffer.clear();
        if self.stopped {
            return Ok(None);
        }
        // One byte past the limit shows that the line exceeds it.
        let mut bounded = (&mut self.reader).take(MAX_LINE_BYTES_PLUS_ONE);
        let read = bounded.read_until(b'\n', &mut self.buffer);
        self.stopped = read.is_err();
        if read? == 0 {
            return Ok(None);
        }
        // The entire physical line has been consumed even if decoding fails.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: u64 physical line counter increments once per read_until line"
        )]
        {
            self.line_no += 1;
        }
        if self.buffer.len() > MAX_LINE_BYTES {
            self.stopped = true;
            self.buffer = Vec::new();
            return Err(Rf2Error::LineTooLong {
                line: self.line_no,
                limit: MAX_LINE_BYTES,
            });
        }
        let line = std::str::from_utf8(&self.buffer).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: {error}", self.line_no),
            )
        })?;
        let line = line
            .strip_suffix("\r\n")
            .or_else(|| line.strip_suffix('\n'))
            .or_else(|| line.strip_suffix('\r'))
            .unwrap_or(line);
        Ok(Some((self.line_no, line)))
    }
}

impl<R: BufRead, T: Rf2Record> Iterator for Rf2Reader<R, T> {
    type Item = Result<T, Rf2Error>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let order = self.order;
            let (line_no, line) = match self.read_line().transpose()? {
                Ok(row) => row,
                Err(error) => return Some(Err(error)),
            };
            if line.is_empty() {
                continue;
            }
            let mut fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != T::HEADER.len() {
                return Some(Err(Rf2Error::ColumnCount {
                    line: line_no,
                    expected: T::HEADER.len(),
                    found: fields.len(),
                }));
            }
            if let Some(order) = order {
                fields = order
                    .iter()
                    .filter_map(|&column| fields.get(column).copied())
                    .collect();
            }
            return Some(match T::parse_fields(&fields) {
                Ok(record) => Ok(record),
                Err(e) => Err(Rf2Error::Field {
                    line: line_no,
                    column: e.column,
                    message: e.message,
                }),
            });
        }
    }
}

/// Reads an entire RF2 file into a `Vec`, stopping at the first error.
pub fn read_all<R: BufRead, T: Rf2Record>(reader: R) -> Result<Vec<T>, Rf2Error> {
    Rf2Reader::<R, T>::new(reader)?.collect()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::refset::{ComponentAnnotationRefsetMember, MemberAnnotationRefsetMember};
    use snomed_core::components::{AlternateIdentifier, Concept, RelationshipConcreteValue};
    use snomed_core::concrete_value::ConcreteValue;
    use snomed_core::sctid::{ComponentType, SctId};
    use std::io::{self, BufRead, BufReader, Cursor, Read};

    const HEADER: &str = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId";

    #[test]
    fn a_line_over_the_limit_stops_the_reader_without_reading_it_all() {
        // Endless input with no newline: this only returns if it is bounded.
        let endless = BufReader::new(io::repeat(b'a'));
        assert!(matches!(
            Rf2Reader::<_, Concept>::new(endless),
            Err(Rf2Error::LineTooLong {
                line: 1,
                limit: 16_777_216 // 16 MiB, as documented
            })
        ));

        let rows = Cursor::new(format!("{HEADER}\n")).chain(BufReader::new(io::repeat(b'a')));
        let mut reader = Rf2Reader::<_, Concept>::new(rows).unwrap();
        assert!(matches!(
            reader.next(),
            Some(Err(Rf2Error::LineTooLong { line: 2, .. }))
        ));
        assert!(reader.next().is_none());

        // A line of exactly the limit is read, and fails only as a row.
        let longest = format!("{HEADER}\n{}\n", "a".repeat(MAX_LINE_BYTES - 1));
        let mut reader = Rf2Reader::<_, Concept>::new(longest.as_bytes()).unwrap();
        assert!(matches!(
            reader.next(),
            Some(Err(Rf2Error::ColumnCount { line: 2, .. }))
        ));
    }

    #[test]
    fn a_failing_input_ends_the_rows_after_one_error() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::ConnectionReset.into())
            }
        }
        let rows = Cursor::new(format!("{HEADER}\n")).chain(BufReader::new(Broken));
        let results: Vec<_> = Rf2Reader::<_, Concept>::new(rows).unwrap().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(Rf2Error::Io(error))] if error.kind() == io::ErrorKind::ConnectionReset
        ));
    }

    #[test]
    fn reads_concepts_with_crlf_and_bom() {
        let data = format!(
            "\u{feff}{HEADER}\r\n138875005\t20190731\t1\t900000000000207008\t900000000000074008\r\n\r\n"
        );
        let concepts: Vec<Concept> = read_all(data.as_bytes()).unwrap();
        assert_eq!(concepts.len(), 1);
        assert_eq!(concepts[0].id.as_u64(), 138875005);
        assert!(concepts[0].active);
    }

    #[test]
    fn reads_and_validates_alternate_identifiers() {
        let scheme = SctId::compose(2001, ComponentType::Concept, None).unwrap();
        let component = SctId::compose(2002, ComponentType::Concept, None).unwrap();
        let data = format!(
            "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId\n\
             L-1000\t20250321\t1\t900000000000207008\t{scheme}\t{component}\n"
        );
        let rows: Vec<AlternateIdentifier> = read_all(data.as_bytes()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].alternate_identifier, "L-1000");
        assert_eq!(rows[0].identifier_scheme_id, scheme);
        assert_eq!(rows[0].referenced_component_id, component);

        for (invalid, column) in [
            (data.replace("L-1000\t", "\t"), "alternateIdentifier"),
            (data.replace("20250321", "20251340"), "effectiveTime"),
            (data.replace("20250321", "20250431"), "effectiveTime"),
            (data.replace("\t1\t", "\tmaybe\t"), "active"),
            (
                data.replace("900000000000207008", "not-an-sctid"),
                "moduleId",
            ),
            (
                data.replace(&scheme.to_string(), "not-an-sctid"),
                "identifierSchemeId",
            ),
            (
                data.replace(&component.to_string(), "not-an-sctid"),
                "referencedComponentId",
            ),
        ] {
            assert!(
                matches!(
                    read_all::<_, AlternateIdentifier>(invalid.as_bytes()),
                    Err(Rf2Error::Field { column: actual, .. }) if actual == column
                ),
                "invalid {column} did not report that column"
            );
        }
    }

    #[test]
    fn reads_concrete_relationship_values_without_losing_decimal_precision() {
        let relationship = SctId::compose(3001, ComponentType::Relationship, None).unwrap();
        let source = SctId::compose(3002, ComponentType::Concept, None).unwrap();
        let data = format!(
            "id\teffectiveTime\tactive\tmoduleId\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
             {relationship}\t20250321\t1\t900000000000207008\t{source}\t#1.50\t2\t116680003\t900000000000011006\t900000000000451002\n"
        );
        let rows: Vec<RelationshipConcreteValue> = read_all(data.as_bytes()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].value, ConcreteValue::Number("1.50".to_string()));
        assert_eq!(rows[0].relationship_group, 2);
    }

    #[test]
    fn rejects_wrong_header() {
        let data = "id\teffectiveTime\tactive\tmoduleId\twrongColumn\n";
        let err = read_all::<_, Concept>(data.as_bytes()).unwrap_err();
        assert!(matches!(err, Rf2Error::Header { .. }), "{err}");
    }

    #[test]
    fn maps_an_older_identifier_header_by_column_name() {
        // spec/07-identifier-file.md rule 1.
        let row = "900000000000294009\tabc-1\t20130731\t1\t900000000000207008\t138875005";
        let data = format!(
            "identifierSchemeId\talternateIdentifier\teffectiveTime\tactive\tmoduleId\t\
             referencedComponentId\r\n{row}\r\n{row}\textra\r\n"
        );
        let mut rows = Rf2Reader::<_, AlternateIdentifier>::new(data.as_bytes()).unwrap();
        let first = rows.next().unwrap().unwrap();
        assert_eq!(first.alternate_identifier, "abc-1");
        assert_eq!(first.effective_time.as_u32(), 20130731);
        assert!(first.active);
        assert_eq!(first.module_id.as_u64(), 900000000000207008);
        assert_eq!(first.identifier_scheme_id.as_u64(), 900000000000294009);
        assert_eq!(first.referenced_component_id.as_u64(), 138875005);
        // The column count is still that of the file.
        assert!(matches!(
            rows.next(),
            Some(Err(Rf2Error::ColumnCount {
                line: 3,
                found: 7,
                ..
            }))
        ));
    }

    #[test]
    fn every_header_variant_is_a_reordering_of_the_header() {
        fn check<T: Rf2Record>(variants: usize) {
            assert_eq!(T::HEADER_VARIANTS.len(), variants);
            for variant in T::HEADER_VARIANTS {
                let mut order = variant.order.to_vec();
                order.sort_unstable();
                assert!(order.into_iter().eq(0..T::HEADER.len()));
                for (name, &column) in T::HEADER.iter().zip(variant.order) {
                    let found = variant.header[column];
                    let renamed = (*name, found) == ("languageDialectCode", "languageCode");
                    assert!(*name == found || renamed, "{name} is read from {found}");
                }
                let header = variant.header.join("\t");
                assert!(Rf2Reader::<_, T>::new(header.as_bytes()).is_ok());
            }
        }
        check::<Concept>(0);
        check::<AlternateIdentifier>(1);
        check::<ComponentAnnotationRefsetMember>(1);
        check::<MemberAnnotationRefsetMember>(1);
    }

    #[test]
    fn rejects_missing_header() {
        let err = read_all::<_, Concept>("".as_bytes()).unwrap_err();
        assert!(matches!(err, Rf2Error::MissingHeader));
    }

    #[test]
    fn reports_invalid_utf8_in_the_header_as_line_one() {
        let err = read_all::<_, Concept>(&b"bad\xffheader\n"[..]).unwrap_err();
        assert!(matches!(&err, Rf2Error::Io(e) if e.kind() == io::ErrorKind::InvalidData));
        assert!(err.to_string().contains("line 1"), "{err}");
    }

    struct FailingRead;

    impl Read for FailingRead {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("synthetic read failure"))
        }
    }

    impl BufRead for FailingRead {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            Err(io::Error::other("synthetic read failure"))
        }

        fn consume(&mut self, _amt: usize) {}
    }

    #[test]
    fn reports_an_io_error_after_a_valid_header() {
        let mut direct = FailingRead;
        let mut empty = [];
        let _ = direct.read(&mut empty).unwrap_err();

        let header = format!("{HEADER}\n");
        let reader = Cursor::new(header.into_bytes()).chain(FailingRead);
        let mut rows = Rf2Reader::<_, Concept>::new(reader).unwrap();
        let error = rows.next().unwrap().unwrap_err();
        assert!(matches!(error, Rf2Error::Io(_)));
    }

    #[test]
    fn reports_an_io_error_while_reading_the_header() {
        let error = match Rf2Reader::<_, Concept>::new(BufReader::new(FailingRead)) {
            Ok(_) => panic!("a failing reader unexpectedly produced an RF2 reader"),
            Err(error) => error,
        };
        assert!(matches!(error, Rf2Error::Io(_)));
    }

    #[test]
    fn reports_line_numbers() {
        let data = format!(
            "{HEADER}\n138875005\t20190731\t1\t900000000000207008\t900000000000074008\n138875005\t20190731\tX\t900000000000207008\t900000000000074008\n"
        );
        let err = read_all::<_, Concept>(data.as_bytes()).unwrap_err();
        match err {
            Rf2Error::Field { line, column, .. } => {
                assert_eq!(line, 3);
                assert_eq!(column, "active");
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn reports_column_count() {
        let data = format!("{HEADER}\n138875005\t20190731\t1\n");
        let err = read_all::<_, Concept>(data.as_bytes()).unwrap_err();
        assert!(matches!(
            err,
            Rf2Error::ColumnCount {
                line: 2,
                expected: 5,
                found: 3
            }
        ));
    }

    #[test]
    fn invalid_utf8_does_not_shift_later_row_diagnostics() {
        let mut data = format!("{HEADER}\r\n").into_bytes();
        data.extend_from_slice(b"\xff\r\n\r\nwrong count\n138875005\t20190731\tX\t900000000000207008\t900000000000074008");
        let mut rows = Rf2Reader::<_, Concept>::new(&data[..]).unwrap();
        let encoding = rows.next().unwrap().unwrap_err();
        assert!(matches!(&encoding, Rf2Error::Io(e) if e.kind() == io::ErrorKind::InvalidData));
        assert!(matches!(
            rows.next(),
            Some(Err(Rf2Error::ColumnCount { line: 4, .. }))
        ));
        assert!(matches!(
            rows.next(),
            Some(Err(Rf2Error::Field {
                line: 5,
                column: "active",
                ..
            }))
        ));
        assert!(rows.next().is_none());
        assert!(encoding.to_string().contains("line 2"), "{encoding}");
    }

    #[test]
    fn rejects_a_row_whose_id_partition_names_another_component_type() {
        // spec/05 rule 1 via the reader: a description id (partition 01) in
        // a Concept file is a malformed file, and the error names the column.
        let description_id = SctId::compose(1001, ComponentType::Description, None).unwrap();
        let file = format!(
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
             {description_id}\t20240101\t1\t900000000000207008\t900000000000074008\n"
        );
        let mut reader = Rf2Reader::<_, Concept>::new(file.as_bytes()).unwrap();
        match reader.next() {
            Some(Err(Rf2Error::Field { line, column, .. })) => {
                assert_eq!(line, 2);
                assert_eq!(column, "id");
            }
            other => panic!("expected a field error on line 2, got {other:?}"),
        }
    }
}
