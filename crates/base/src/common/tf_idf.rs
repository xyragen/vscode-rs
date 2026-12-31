// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/tfIdf.ts.
//!
//! Term matching uses a hand written Unicode aware scanner in place of the regular expressions
//! with Unicode property classes. Letter and numeric characters are detected with the Rust
//! character predicates.

use std::collections::HashMap;
use std::sync::Arc;

use crate::common::cancellation::CancellationToken;

type SparseEmbedding = HashMap<String, f64>;
type TermFrequencies = HashMap<String, usize>;
type DocumentOccurrences = HashMap<String, usize>;

/// Input document for [`TfIdfCalculator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TfIdfDocument {
    pub key: String,
    pub text_chunks: Vec<String>,
}

/// Score for a document key. Unbounded number.
#[derive(Debug, Clone, PartialEq)]
pub struct TfIdfScore {
    pub key: String,
    pub score: f64,
}

/// Score for a document key. Number between 0 and 1.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedTfIdfScore {
    pub key: String,
    pub score: f64,
}

#[derive(Debug, Clone)]
struct DocumentChunkEntry {
    #[allow(dead_code)]
    text: String,
    tf: TermFrequencies,
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn has_three_consecutive_letters(part: &str) -> bool {
    let mut run = 0;
    for character in part.chars() {
        if character.is_alphabetic() {
            run += 1;
            if run >= 3 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn camel_parts(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut parts = Vec::new();
    let mut current = String::new();
    for (index, character) in chars.iter().enumerate() {
        if index > 0
            && chars[index - 1].is_ascii_lowercase()
            && character.is_ascii_uppercase()
        {
            parts.push(std::mem::take(&mut current));
        }
        current.push(*character);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Breaks a string into normalized terms (words of at least three characters that start with a
/// letter) and parts of camel case words.
pub fn split_terms(input: &str) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let mut terms = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let character = chars[index];
        let starts_at_boundary = index == 0 || !is_word_char(chars[index - 1]);
        if character.is_alphabetic() && starts_at_boundary {
            let mut end = index;
            while end < chars.len() && (chars[end].is_alphabetic() || chars[end].is_numeric()) {
                end += 1;
            }
            let ends_at_boundary = end == chars.len() || !is_word_char(chars[end]);
            if end - index >= 3 && ends_at_boundary {
                let word: String = chars[index..end].iter().collect();
                terms.push(word.to_lowercase());
                let parts = camel_parts(&word);
                if parts.len() > 1 {
                    for part in parts {
                        if part.chars().count() > 2 && has_three_consecutive_letters(&part) {
                            terms.push(part.to_lowercase());
                        }
                    }
                }
                index = end;
                continue;
            }
            index = end.max(index + 1);
            continue;
        }
        index += 1;
    }

    terms
}

/// Counts how many times each term appears in a string.
pub fn term_frequencies(input: &str) -> TermFrequencies {
    let mut frequencies = HashMap::new();
    for term in split_terms(input) {
        *frequencies.entry(term).or_insert(0) += 1;
    }
    frequencies
}

/// Implementation of term frequency-inverse document frequency for documents with one or more
/// chunks of text.
#[derive(Debug, Default)]
pub struct TfIdfCalculator {
    chunk_count: usize,
    chunk_occurrences: DocumentOccurrences,
    documents: Vec<(String, Vec<DocumentChunkEntry>)>,
}

impl TfIdfCalculator {
    /// Creates an empty calculator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the documents with the given keys. Existing documents with the same keys are
    /// removed first.
    pub fn update_documents(&mut self, documents: &[TfIdfDocument]) -> &mut Self {
        for document in documents {
            self.delete_document(&document.key);
        }

        for document in documents {
            let mut chunks = Vec::new();
            for text in &document.text_chunks {
                let tf = term_frequencies(text);
                for term in tf.keys() {
                    *self.chunk_occurrences.entry(term.clone()).or_insert(0) += 1;
                }
                chunks.push(DocumentChunkEntry {
                    text: text.clone(),
                    tf,
                });
            }

            self.chunk_count += chunks.len();
            if let Some((_, existing_chunks)) = self
                .documents
                .iter_mut()
                .find(|(key, _)| key == &document.key)
            {
                *existing_chunks = chunks;
            } else {
                self.documents.push((document.key.clone(), chunks));
            }
        }
        self
    }

    /// Removes a document and updates the term occurrences.
    pub fn delete_document(&mut self, key: &str) {
        let Some(position) = self.documents.iter().position(|(doc_key, _)| doc_key == key) else {
            return;
        };
        let (_, chunks) = self.documents.remove(position);
        self.chunk_count -= chunks.len();

        for chunk in chunks {
            for term in chunk.tf.keys() {
                if let Some(current_occurrences) = self.chunk_occurrences.get(term).copied() {
                    if current_occurrences <= 1 {
                        self.chunk_occurrences.remove(term);
                    } else {
                        self.chunk_occurrences.insert(term.clone(), current_occurrences - 1);
                    }
                }
            }
        }
    }

    /// Counts the number of chunks, including all documents. Mainly useful for tests and stats.
    pub fn chunk_count(&self) -> usize {
        self.chunk_count
    }

    fn compute_similarity_score(
        &self,
        chunk: &DocumentChunkEntry,
        query_embedding: &SparseEmbedding,
        idf_cache: &mut HashMap<String, f64>,
    ) -> f64 {
        let mut sum = 0.0;
        for (term, term_tfidf) in query_embedding {
            let Some(chunk_tf) = chunk.tf.get(term) else {
                continue;
            };
            let chunk_idf = match idf_cache.get(term) {
                Some(value) => *value,
                None => {
                    let value = self.compute_idf(term);
                    idf_cache.insert(term.clone(), value);
                    value
                }
            };
            let chunk_tfidf = *chunk_tf as f64 * chunk_idf;
            sum += chunk_tfidf * term_tfidf;
        }
        sum
    }

    fn compute_embedding(&self, input: &str) -> SparseEmbedding {
        let tf = term_frequencies(input);
        self.compute_tfidf(&tf)
    }

    fn compute_idf(&self, term: &str) -> f64 {
        let chunk_occurrences = self.chunk_occurrences.get(term).copied().unwrap_or(0);
        if chunk_occurrences > 0 {
            ((self.chunk_count as f64 + 1.0) / chunk_occurrences as f64).ln()
        } else {
            0.0
        }
    }

    fn compute_tfidf(&self, term_frequencies: &TermFrequencies) -> SparseEmbedding {
        let mut embedding = HashMap::new();
        for (word, occurrences) in term_frequencies {
            let idf = self.compute_idf(word);
            if idf > 0.0 {
                embedding.insert(word.clone(), *occurrences as f64 * idf);
            }
        }
        embedding
    }

    /// Computes a score for every document chunk with a positive similarity to the query. Stops
    /// early and returns an empty list when the token is cancelled.
    pub fn calculate_scores(
        &self,
        query: &str,
        token: Arc<dyn CancellationToken>,
    ) -> Vec<TfIdfScore> {
        let embedding = self.compute_embedding(query);
        let mut idf_cache: HashMap<String, f64> = HashMap::new();
        let mut scores = Vec::new();

        for (key, chunks) in &self.documents {
            if token.is_cancellation_requested() {
                return Vec::new();
            }
            for chunk in chunks {
                let score = self.compute_similarity_score(chunk, &embedding, &mut idf_cache);
                if score > 0.0 {
                    scores.push(TfIdfScore {
                        key: key.clone(),
                        score,
                    });
                }
            }
        }

        scores
    }
}

/// Normalizes the scores to be between 0 and 1 and sorts them in descending order.
pub fn normalize_tf_idf_scores(scores: Vec<TfIdfScore>) -> Vec<NormalizedTfIdfScore> {
    let mut result = scores;
    result.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let max = result.first().map(|score| score.score).unwrap_or(0.0);
    result
        .into_iter()
        .map(|score| NormalizedTfIdfScore {
            key: score.key,
            score: if max > 0.0 { score.score / max } else { score.score },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::cancellation;

    #[test]
    fn split_terms_handles_camel_case_and_minimum_length() {
        assert_eq!(
            split_terms("Hello world fooBarBaz ab_cd 123 abc123"),
            vec![
                "hello".to_string(),
                "world".to_string(),
                "foobarbaz".to_string(),
                "foo".to_string(),
                "bar".to_string(),
                "baz".to_string(),
                "abc123".to_string(),
            ]
        );
        assert_eq!(split_terms("a ab abc"), vec!["abc".to_string()]);
        assert_eq!(split_terms("foo_bar"), Vec::<String>::new());
        assert!(split_terms("").is_empty());
    }

    #[test]
    fn term_frequencies_count_terms() {
        let frequencies = term_frequencies("apple apple banana");
        assert_eq!(frequencies.get("apple"), Some(&2));
        assert_eq!(frequencies.get("banana"), Some(&1));
        assert_eq!(frequencies.len(), 2);
    }

    #[test]
    fn scores_documents_and_updates() {
        let mut calculator = TfIdfCalculator::new();
        calculator.update_documents(&[
            TfIdfDocument {
                key: "one".to_string(),
                text_chunks: vec!["the quick brown fox".to_string()],
            },
            TfIdfDocument {
                key: "two".to_string(),
                text_chunks: vec!["lazy dog sleeps".to_string(), "quick dog".to_string()],
            },
        ]);
        assert_eq!(calculator.chunk_count(), 3);

        let scores = calculator.calculate_scores("quick fox", cancellation::none());
        assert!(scores.iter().any(|score| score.key == "one" && score.score > 0.0));
        assert!(scores.iter().any(|score| score.key == "two" && score.score > 0.0));

        let normalized = normalize_tf_idf_scores(scores);
        assert!(!normalized.is_empty());
        assert_eq!(normalized[0].score, 1.0);
        for score in &normalized {
            assert!(score.score > 0.0 && score.score <= 1.0);
        }

        calculator.delete_document("one");
        assert_eq!(calculator.chunk_count(), 2);
        let scores = calculator.calculate_scores("quick fox", cancellation::none());
        assert!(scores.iter().all(|score| score.key != "one"));

        let cancelled = calculator.calculate_scores("quick", cancellation::cancelled());
        assert!(cancelled.is_empty());

        calculator.update_documents(&[TfIdfDocument {
            key: "two".to_string(),
            text_chunks: vec!["new text".to_string()],
        }]);
        assert_eq!(calculator.chunk_count(), 1);
        let scores = calculator.calculate_scores("quick", cancellation::none());
        assert!(scores.is_empty());
    }

    #[test]
    fn normalize_sorts_descending() {
        let normalized = normalize_tf_idf_scores(vec![
            TfIdfScore {
                key: "a".to_string(),
                score: 1.0,
            },
            TfIdfScore {
                key: "b".to_string(),
                score: 4.0,
            },
            TfIdfScore {
                key: "c".to_string(),
                score: 2.0,
            },
        ]);
        assert_eq!(normalized[0].key, "b");
        assert_eq!(normalized[0].score, 1.0);
        assert_eq!(normalized[1].score, 0.5);
        assert_eq!(normalized[2].score, 0.25);
        assert!(normalize_tf_idf_scores(Vec::new()).is_empty());
    }
}
