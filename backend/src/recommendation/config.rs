//! Explicit ranking configuration.
//!
//! Every weight lives here so a ranking decision can always be traced
//! back to a number a human chose. There is intentionally **no**
//! popularity weight: likes/comments/shares are not treated as evidence
//! of quality, so they cannot buy a higher rank.

use serde::{Deserialize, Serialize};

use super::RecoError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankingConfig {
    /// How closely content matches the reader's stated interests.
    pub relevance_weight: f64,
    /// Completeness, clarity, usefulness.
    pub quality_weight: f64,
    /// Recency (with an evergreen floor for tutorials/books).
    pub freshness_weight: f64,
    /// Whether the content actually teaches something.
    pub learning_weight: f64,
    /// Source transparency, evidence quality, corrections.
    pub credibility_weight: f64,
    /// Explicit feedback (saves, topic preferences).
    pub feedback_weight: f64,
    /// Days for freshness to halve. Old & valuable content decays to a
    /// floor (see `evergreen_floor`) instead of disappearing.
    pub freshness_half_life_days: f64,
    /// Minimum freshness for evergreen content with real learning value.
    pub evergreen_floor: f64,
    /// How strongly spam/bait/duplicate penalties cut the score (0..=1).
    pub penalty_strength: f64,
    /// Posts with spam at or above this are excluded outright.
    pub spam_exclude_threshold: f64,
    /// Small bonus for new creators with proven quality signals, so good
    /// work from unknown authors gets fair exposure.
    pub new_creator_bonus: f64,
    /// Greedy diversity reranking: penalty per repeated topic share.
    pub diversity_topic_penalty: f64,
    /// Greedy diversity reranking: penalty per repeated author share.
    pub diversity_author_penalty: f64,
}

impl Default for RankingConfig {
    fn default() -> Self {
        Self {
            relevance_weight: 0.25,
            quality_weight: 0.25,
            freshness_weight: 0.10,
            learning_weight: 0.20,
            credibility_weight: 0.15,
            feedback_weight: 0.05,
            freshness_half_life_days: 30.0,
            evergreen_floor: 0.35,
            penalty_strength: 0.6,
            spam_exclude_threshold: 0.9,
            new_creator_bonus: 0.03,
            diversity_topic_penalty: 0.08,
            diversity_author_penalty: 0.08,
        }
    }
}

fn check_range(name: &str, value: f64, min: f64, max: f64) -> Result<(), RecoError> {
    if !value.is_finite() || value < min || value > max {
        return Err(RecoError::InvalidConfig(format!(
            "{name} must be a finite value in {min}..={max}, got {value}"
        )));
    }
    Ok(())
}

impl RankingConfig {
    pub fn validate(&self) -> Result<(), RecoError> {
        for (name, w) in [
            ("relevance_weight", self.relevance_weight),
            ("quality_weight", self.quality_weight),
            ("freshness_weight", self.freshness_weight),
            ("learning_weight", self.learning_weight),
            ("credibility_weight", self.credibility_weight),
            ("feedback_weight", self.feedback_weight),
        ] {
            check_range(name, w, 0.0, 1.0)?;
        }
        let sum = self.relevance_weight
            + self.quality_weight
            + self.freshness_weight
            + self.learning_weight
            + self.credibility_weight
            + self.feedback_weight;
        if (sum - 1.0).abs() > 1e-6 {
            return Err(RecoError::InvalidConfig(format!(
                "ranking weights must sum to 1.0, got {sum}"
            )));
        }
        check_range(
            "freshness_half_life_days",
            self.freshness_half_life_days,
            0.1,
            3650.0,
        )?;
        check_range("evergreen_floor", self.evergreen_floor, 0.0, 1.0)?;
        check_range("penalty_strength", self.penalty_strength, 0.0, 1.0)?;
        check_range(
            "spam_exclude_threshold",
            self.spam_exclude_threshold,
            0.0,
            1.0,
        )?;
        check_range("new_creator_bonus", self.new_creator_bonus, 0.0, 0.25)?;
        check_range(
            "diversity_topic_penalty",
            self.diversity_topic_penalty,
            0.0,
            1.0,
        )?;
        check_range(
            "diversity_author_penalty",
            self.diversity_author_penalty,
            0.0,
            1.0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid_and_weights_sum_to_one() {
        assert!(RankingConfig::default().validate().is_ok());
    }

    #[test]
    fn weights_that_do_not_sum_to_one_are_rejected() {
        let config = RankingConfig {
            relevance_weight: 0.9,
            ..Default::default()
        };
        let err = config.validate().unwrap_err();
        assert!(err.to_string().contains("sum to 1.0"), "{err}");
    }

    #[test]
    fn negative_and_non_finite_weights_are_rejected() {
        let config = RankingConfig {
            quality_weight: -0.1,
            relevance_weight: 0.35,
            ..Default::default()
        };
        assert!(config.validate().is_err());

        let config = RankingConfig {
            learning_weight: f64::NAN,
            ..Default::default()
        };
        assert!(config.validate().is_err());
    }
}
