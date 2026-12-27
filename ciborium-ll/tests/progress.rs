// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]
use ciborium_ll::{Decoder, Error, Header};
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
        let mut input = vec![0x60 + text.len() as u8];
        input.extend_from_slice(text.as_bytes());
        for size in 0..=5 {
            let empty = Rc::new(Cell::new(0));
            let reader = BudgetRead {
                input: &input,
                empty: empty.clone(),
            };
            let mut decoder = Decoder::from(reader);
            let len = match decoder.pull().unwrap() {
                Header::Text(len) => len,
                _ => panic!(),
            };
            let mut segments = decoder.text(len);
            let mut segment = segments.pull().unwrap().unwrap();
            let mut scratch = vec![0; size];
            let mut syntax = false;
            let mut output = String::new();
            let mut done = false;
            // The original code is finite in this test, even if it returns no progress.
            for _ in 0..8 {
                match segment.pull(&mut scratch) {
                    Ok(Some(chunk)) => output.push_str(chunk),
                    Ok(None) => {
                        done = true;
                        break;
                    }
                    Err(Error::Syntax(_)) => {
                        syntax = true;
                        break;
                    }
                    Err(e) => panic!("unexpected error: {e:?}"),
                }
            }
            if size < text.len() {
                assert!(syntax, "text={text:?}, size={size}");
            } else {
                assert!(done);
                assert_eq!(output, text);
            }
            assert!(empty.get() <= 8);
        }
    }
}
#[test]
fn byte_segments_preserve_small_buffer_progress() {
    for size in 0..=5 {
        let empty = Rc::new(Cell::new(0));
        let reader = BudgetRead {
            input: &[0x42, 1, 2],
            empty: empty.clone(),
        };
        let mut decoder = Decoder::from(reader);
        let len = match decoder.pull().unwrap() {
            Header::Bytes(len) => len,
            _ => panic!(),
        };
        let mut segments = decoder.bytes(len);
        let mut segment = segments.pull().unwrap().unwrap();
        let mut scratch = vec![0; size];
        if size == 0 {
            assert!(matches!(segment.pull(&mut scratch), Err(Error::Syntax(_))));
        } else {
            let mut output = Vec::new();
            for _ in 0..4 {
                match segment.pull(&mut scratch).unwrap() {
                    Some(chunk) => output.extend_from_slice(chunk),
                    None => break,
                }
            }
            assert_eq!(output, [1, 2]);
            assert_eq!(segment.left(), 0);
        }
        assert!(empty.get() <= 8);
    }
}
