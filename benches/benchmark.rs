use cow_utils::CowUtils;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::borrow::Cow;

fn bench_replace(c: &mut Criterion) {
    let input = "a".repeat(40);

    let mut g = c.benchmark_group(format!("Replace in {:?}", input));
    for params in &[("a", ""), ("b", "c"), ("a", "b")] {
        g.bench_with_input(
            BenchmarkId::new("replace", format_args!("{params:?}")),
            params,
            |b, (from, to)| b.iter(|| input.replace(from, to)),
        );
        g.bench_with_input(
            BenchmarkId::new("cow_replace", format_args!("{params:?}")),
            params,
            |b, (from, to)| b.iter(|| input.cow_replace(from, to)),
        );
    }
    g.finish();
}

/// Benchmarks a case mapping against its `cow_` variant. `kept` and
/// `changed` are ASCII chars that the mapping keeps and changes, and
/// `kept_non_ascii` and `changed_non_ascii` the same for non-ASCII chars.
fn bench_case(
    c: &mut Criterion,
    name: &str,
    [kept, changed, kept_non_ascii, changed_non_ascii]: [char; 4],
    std_fn: fn(&str) -> String,
    cow_fn: fn(&str) -> Cow<str>,
) {
    let repeat = |c: char, n: usize| c.to_string().repeat(n);
    let mut g = c.benchmark_group(name);
    for ref input in [
        repeat(changed, 40),
        repeat(kept, 40),
        repeat(kept, 20) + &repeat(changed, 20),
        repeat(kept, 200) + &repeat(kept_non_ascii, 1) + &repeat(kept, 200),
        repeat(kept, 400) + &repeat(changed_non_ascii, 1),
        repeat(kept_non_ascii, 200) + &repeat(changed_non_ascii, 1),
    ] {
        // Name inputs by their runs of equal chars, e.g. "ax20 + Ax20".
        let mut runs: Vec<(char, usize)> = Vec::new();
        for c in input.chars() {
            match runs.last_mut() {
                Some((last, n)) if *last == c => *n += 1,
                _ => runs.push((c, 1)),
            }
        }
        let input_name = runs
            .iter()
            .map(|&(c, n)| {
                if n == 1 {
                    c.to_string()
                } else {
                    format!("{c}x{n}")
                }
            })
            .collect::<Vec<_>>()
            .join(" + ");
        g.bench_with_input(BenchmarkId::new("std", &input_name), input, |b, input| {
            b.iter(|| std_fn(input))
        });
        g.bench_with_input(BenchmarkId::new("cow", &input_name), input, |b, input| {
            b.iter(|| cow_fn(input))
        });
    }
    g.finish();
}

fn bench_cases(c: &mut Criterion) {
    let lower = ['a', 'A', 'é', 'É'];
    let upper = ['A', 'a', 'É', 'é'];
    bench_case(c, "To Lowercase", lower, str::to_lowercase, |s| {
        s.cow_to_lowercase()
    });
    bench_case(c, "To Uppercase", upper, str::to_uppercase, |s| {
        s.cow_to_uppercase()
    });
    bench_case(
        c,
        "To ASCII Lowercase",
        lower,
        str::to_ascii_lowercase,
        |s| s.cow_to_ascii_lowercase(),
    );
    bench_case(
        c,
        "To ASCII Uppercase",
        upper,
        str::to_ascii_uppercase,
        |s| s.cow_to_ascii_uppercase(),
    );
}

criterion_group!(benches, bench_replace, bench_cases);
criterion_main!(benches);
