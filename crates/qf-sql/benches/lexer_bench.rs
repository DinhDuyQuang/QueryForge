use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};
use qf_sql::{split, SqlMode};

fn build_sample_payload() -> String {
    let unit = "INSERT INTO `orders` (`id`, `customer_name`, `amount`, `notes`) VALUES (1001, 'Alice; Bob', 42.50, 'line1\\nline2');\n";
    let mut out = String::with_capacity(unit.len() * 10_000);
    for _ in 0..10_000 {
        out.push_str(unit);
    }
    out
}

fn bench_split(c: &mut Criterion) {
    let payload = build_sample_payload();
    let mut group = c.benchmark_group("qf_sql_split");
    group.throughput(Throughput::Bytes(payload.len() as u64));
    group.bench_function("split_1mb_inserts", |b| {
        b.iter(|| {
            let stmts = split(black_box(&payload), SqlMode::default());
            black_box(stmts.len())
        });
    });
    group.finish();
}

criterion_group!(benches, bench_split);
criterion_main!(benches);
