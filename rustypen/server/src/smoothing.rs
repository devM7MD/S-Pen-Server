#[derive(Debug, Clone, Copy)]
pub struct OneEuroFilter {
    min_cutoff: f64,
    beta: f64,
    derivative_cutoff: f64,
    previous_value: Option<f64>,
    previous_derivative: f64,
}

impl OneEuroFilter {
    pub fn new(min_cutoff: f64, beta: f64) -> Self {
        Self {
            min_cutoff,
            beta,
            derivative_cutoff: 1.0,
            previous_value: None,
            previous_derivative: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.previous_value = None;
        self.previous_derivative = 0.0;
    }

    pub fn filter(&mut self, value: f64, dt_seconds: f64) -> f64 {
        let Some(previous_value) = self.previous_value else {
            self.previous_value = Some(value);
            return value;
        };

        let dt = dt_seconds.clamp(0.001, 0.1);
        let derivative = (value - previous_value) / dt;
        let filtered_derivative = low_pass(
            derivative,
            self.previous_derivative,
            smoothing_alpha(self.derivative_cutoff, dt),
        );
        let cutoff = self.min_cutoff + self.beta * filtered_derivative.abs();
        let filtered_value = low_pass(value, previous_value, smoothing_alpha(cutoff, dt));

        self.previous_value = Some(filtered_value);
        self.previous_derivative = filtered_derivative;
        filtered_value
    }
}

fn low_pass(value: f64, previous: f64, alpha: f64) -> f64 {
    alpha * value + (1.0 - alpha) * previous
}

fn smoothing_alpha(cutoff: f64, dt_seconds: f64) -> f64 {
    let tau = 1.0 / (2.0 * std::f64::consts::PI * cutoff.max(0.001));
    1.0 / (1.0 + tau / dt_seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooths_a_step_and_reset_starts_fresh() {
        let mut filter = OneEuroFilter::new(1.0, 0.007);
        assert_eq!(filter.filter(0.0, 0.016), 0.0);
        let filtered = filter.filter(1.0, 0.016);
        assert!(filtered > 0.0 && filtered < 1.0);

        filter.reset();
        assert_eq!(filter.filter(0.25, 0.016), 0.25);
    }
}
