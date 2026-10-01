use criterion::{black_box, criterion_group, criterion_main, Criterion};
use rusqlite::Connection;
use sqx_domain::strategy::StrategyStatus;

fn run_baseline(conn: &mut Connection, ids: &[i64], status: StrategyStatus) {
    let tx = conn.transaction().unwrap();
    {
        let mut stmt = tx
            .prepare("UPDATE strategies SET status = ?1, updated_at = ?2 WHERE id = ?3")
            .unwrap();
        for id in ids {
            stmt.execute(rusqlite::params![status.as_str(), 123456789, id])
                .unwrap();
        }
    }
    tx.commit().unwrap();
}

fn run_optimized(conn: &mut Connection, ids: &[i64], status: StrategyStatus) {
    if ids.is_empty() {
        return;
    }
    let tx = conn.transaction().unwrap();

    // SQLite limit for parameters is usually 999 or 32766.
    // Given we have 2 params + chunks, let's use chunk size of ~900
    let chunk_size = 900;
    let status_str = status.as_str();
    let updated_at = 123456789i64;

    for chunk in ids.chunks(chunk_size) {
        let mut sql = String::with_capacity(64 + chunk.len() * 2);
        sql.push_str("UPDATE strategies SET status = ?1, updated_at = ?2 WHERE id IN (");

        for i in 0..chunk.len() {
            if i > 0 {
                sql.push(',');
            }
            sql.push('?');
        }
        sql.push(')');

        let mut stmt = tx.prepare_cached(&sql).unwrap();
        let mut params: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(chunk.len() + 2);
        params.push(&status_str);
        params.push(&updated_at);

        for id in chunk {
            params.push(id);
        }

        stmt.execute(rusqlite::params_from_iter(params)).unwrap();
    }
    tx.commit().unwrap();
}

fn bench_set_status_batch(c: &mut Criterion) {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE strategies (id INTEGER PRIMARY KEY, status TEXT, updated_at INTEGER);",
    )
    .unwrap();

    let mut ids = vec![];
    for i in 0..1000 {
        conn.execute(
            "INSERT INTO strategies (id, status, updated_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![i, "active", 0],
        )
        .unwrap();
        ids.push(i);
    }

    c.bench_function("set_status_batch_baseline", |b| {
        b.iter(|| run_baseline(&mut conn, black_box(&ids), StrategyStatus::Candidate))
    });
    c.bench_function("set_status_batch_optimized", |b| {
        b.iter(|| run_optimized(&mut conn, black_box(&ids), StrategyStatus::Candidate))
    });
}

criterion_group!(benches, bench_set_status_batch);
criterion_main!(benches);
