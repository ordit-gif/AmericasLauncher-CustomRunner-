//! Read-only host CPU feature detection.
//!
//! These are host capabilities only. They do not emulate or translate an Xbox CPU.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CpuFeatures {
    pub sse2: bool,
    pub sse3: bool,
    pub ssse3: bool,
    pub sse41: bool,
    pub sse42: bool,
    pub avx: bool,
    pub avx2: bool,
    pub aes: bool,
    pub fma: bool,
    pub bmi1: bool,
    pub bmi2: bool,
    pub neon: bool,
}

impl CpuFeatures {
    pub fn detected_names(self) -> Vec<&'static str> {
        let mut names = Vec::new();
        for (enabled, name) in [
            (self.sse2, "SSE2"),
            (self.sse3, "SSE3"),
            (self.ssse3, "SSSE3"),
            (self.sse41, "SSE4.1"),
            (self.sse42, "SSE4.2"),
            (self.avx, "AVX"),
            (self.avx2, "AVX2"),
            (self.aes, "AES-NI"),
            (self.fma, "FMA"),
            (self.bmi1, "BMI1"),
            (self.bmi2, "BMI2"),
            (self.neon, "NEON"),
        ] {
            if enabled {
                names.push(name);
            }
        }
        names
    }
}

/// Detects features supported by the current host CPU and OS state.
pub fn detect() -> CpuFeatures {
    let mut features = CpuFeatures::default();

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        features.sse2 = std::is_x86_feature_detected!("sse2");
        features.sse3 = std::is_x86_feature_detected!("sse3");
        features.ssse3 = std::is_x86_feature_detected!("ssse3");
        features.sse41 = std::is_x86_feature_detected!("sse4.1");
        features.sse42 = std::is_x86_feature_detected!("sse4.2");
        features.avx = std::is_x86_feature_detected!("avx");
        features.avx2 = std::is_x86_feature_detected!("avx2");
        features.aes = std::is_x86_feature_detected!("aes");
        features.fma = std::is_x86_feature_detected!("fma");
        features.bmi1 = std::is_x86_feature_detected!("bmi1");
        features.bmi2 = std::is_x86_feature_detected!("bmi2");
    }

    // Advanced SIMD is mandatory in the AArch64 architecture baseline.
    #[cfg(target_arch = "aarch64")]
    {
        features.neon = true;
    }

    features
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detected_feature_names_only_include_enabled_features() {
        let features = CpuFeatures {
            sse2: true,
            avx2: true,
            neon: false,
            ..CpuFeatures::default()
        };
        assert_eq!(features.detected_names(), vec!["SSE2", "AVX2"]);
    }

    #[test]
    fn detection_returns_a_consistent_feature_list() {
        let features = detect();
        let names = features.detected_names();
        assert_eq!(names.contains(&"NEON"), features.neon);
        assert_eq!(names.contains(&"AVX2"), features.avx2);
        assert_eq!(names.contains(&"SSE2"), features.sse2);
    }
}
