// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]
use ciborium::{
    de::{self, Error},
    Value,
};
use serde::Deserialize;
use std::{cell::Cell, rc::Rc};
#[derive(Debug)]
enum ProbeError {
    Eof,
    EmptyReadBudget,
}
struct BudgetRead<'a> {
    input: &'a [u8],
    empty: Rc<Cell<usize>>,
}
impl ciborium_io::Read for BudgetRead<'_> {
    type Error = ProbeError;
    fn read_exact(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
        if bytes.is_empty() {
            let count = self.empty.get();
            if count == 7 {
                return Err(ProbeError::EmptyReadBudget);
            }
            self.empty.set(count + 1);
            return Ok(());
        }
        if self.input.len() < bytes.len() {
            return Err(ProbeError::Eof);
        }
        let (data, rest) = self.input.split_at(bytes.len());
        bytes.copy_from_slice(data);
        self.input = rest;
        Ok(())
    }
}

#[test]
fn finite_budget_progress() {
    for text in ["a", "é", "水", "😀"] {
        let mut encoded = vec![0x60 + text.len() as u8];
        encoded.extend_from_slice(text.as_bytes());
        for size in 0..=5 {
            let empty = Rc::new(Cell::new(0));
            let reader = BudgetRead {
                input: &encoded,
                empty: empty.clone(),
            };
            let mut scratch = vec![0; size];
            let result = de::from_reader_with_buffer::<String, _>(reader, &mut scratch);
            if size < text.len() {
                assert!(
                    matches!(result, Err(Error::Syntax(_))),
                    "text={text:?} size={size} result={result:?}"
                );
            } else {
                assert_eq!(result.unwrap(), text);
            }
            assert!(empty.get() <= 8);
        }
    }
    for size in 0..=5 {
        let empty = Rc::new(Cell::new(0));
        let reader = BudgetRead {
            input: &[0x42, 1, 2],
            empty: empty.clone(),
        };
        let mut scratch = vec![0; size];
        let result = de::from_reader_with_buffer::<Value, _>(reader, &mut scratch);
        if size == 0 {
            assert!(matches!(result, Err(Error::Syntax(_))));
        } else {
            assert_eq!(result.unwrap(), Value::Bytes(vec![1, 2]));
        }
        assert!(empty.get() <= 8);
    }
}
#[test]
fn direct_slice_small_buffers_and_empty_segments() {
    for size in 0..=5 {
        for (input, expected) in [
            (&[0x60][..], Value::Text(String::new())),
            (&[0x40][..], Value::Bytes(Vec::new())),
            (&[0x7f, 0x60, 0xff][..], Value::Text(String::new())),
            (&[0x5f, 0x40, 0xff][..], Value::Bytes(Vec::new())),
        ] {
            let mut scratch = vec![0; size];
            assert_eq!(
                de::from_reader_with_buffer::<Value, _>(input, &mut scratch).unwrap(),
                expected
            );
        }
        for text in ["a", "é", "水", "😀"] {
            if size < text.len() {
                continue;
            }
            let mut input = vec![0x60 + text.len() as u8];
            input.extend_from_slice(text.as_bytes());
            let mut scratch = vec![0; size];
            let result = de::from_reader_with_buffer::<String, _>(input.as_slice(), &mut scratch);
            assert_eq!(result.unwrap(), text);
        }
    }
}
#[test]
fn constructor_paths_share_progress_check() {
    for with_limit in [false, true] {
        for size in 0..=5 {
            let input = &[0x64, 0xf0, 0x9f, 0x98, 0x80][..];
            let empty = Rc::new(Cell::new(0));
            let reader = BudgetRead {
                input,
                empty: empty.clone(),
            };
            let mut scratch = vec![0; size];
            let mut decoder = if with_limit {
                de::deserializer_from_reader_with_buffer_and_recursion_limit(
                    reader,
                    &mut scratch,
                    8,
                )
            } else {
                de::deserializer_from_reader_with_buffer(reader, &mut scratch)
            };
            let result = String::deserialize(&mut decoder);
            if size < 4 {
                assert!(matches!(result, Err(Error::Syntax(_))));
            } else {
                assert_eq!(result.unwrap(), "😀");
            }
        }
    }
}
