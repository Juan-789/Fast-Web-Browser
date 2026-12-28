use criterion::{criterion_group, criterion_main, Criterion};
use insomnio::{
    get_current_pid, get_current_process, get_process_stats
};

fn benchmark_process(c: &mut Criterion) {
    c.bench_function("get_current_pid", |b| {
        b.iter(get_current_pid)
    });
    c.bench_function("get_current_process", |b| {
        b.iter(get_current_process)
    });
    c.bench_function("get_process_stats", |b| {
        b.iter(|| get_process_stats().unwrap())
    });
}

criterion_group!(benches, benchmark_process);
criterion_main!(benches);