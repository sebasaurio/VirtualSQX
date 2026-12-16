use criterion::{criterion_group, criterion_main, Criterion, BatchSize};
use rusqlite::Connection;

fn bench_move_strategies(c: &mut Criterion) {
    let mut group = c.benchmark_group("move_strategies_to_folder");

    group.bench_function("baseline_1000", |b| {
        b.iter_batched(
            || {
                let conn = Connection::open_in_memory().unwrap();
                conn.execute(
                    "CREATE TABLE strategy_folders (strategy_id INTEGER, folder_id INTEGER)",
                    [],
                ).unwrap();
                conn
            },
            |mut conn| {
                let ids: Vec<i64> = (1..=1000).collect();
                let folder_id = Some(1_i64);

                let tx = conn.transaction().unwrap();
                for id in &ids {
                    tx.execute(
                        "DELETE FROM strategy_folders WHERE strategy_id = ?1",
                        rusqlite::params![id],
                    ).unwrap();
                    if let Some(fid) = folder_id {
                        tx.execute(
                            "INSERT INTO strategy_folders (strategy_id, folder_id) VALUES (?1, ?2)",
                            rusqlite::params![id, fid],
                        ).unwrap();
                    }
                }
                tx.commit().unwrap();
            },
            BatchSize::SmallInput,
        )
    });

    group.bench_function("optimized_1000", |b| {
        b.iter_batched(
            || {
                let conn = Connection::open_in_memory().unwrap();
                conn.execute(
                    "CREATE TABLE strategy_folders (strategy_id INTEGER, folder_id INTEGER)",
                    [],
                ).unwrap();
                conn
            },
            |mut conn| {
                let ids: Vec<i64> = (1..=1000).collect();
                let folder_id = Some(1_i64);

                let tx = conn.transaction().unwrap();

                // Chunked DELETE
                for chunk in ids.chunks(400) {
                    let placeholders = chunk.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                    let sql = format!("DELETE FROM strategy_folders WHERE strategy_id IN ({})", placeholders);
                    let params = rusqlite::params_from_iter(chunk);
                    tx.execute(&sql, params).unwrap();
                }

                // Chunked INSERT
                if let Some(fid) = folder_id {
                    for chunk in ids.chunks(400) {
                        let placeholders = chunk.iter().map(|_| "(?, ?)").collect::<Vec<_>>().join(",");
                        let sql = format!("INSERT INTO strategy_folders (strategy_id, folder_id) VALUES {}", placeholders);

                        let mut params = Vec::with_capacity(chunk.len() * 2);
                        for &id in chunk {
                            params.push(rusqlite::types::Value::Integer(id));
                            params.push(rusqlite::types::Value::Integer(fid));
                        }
                        tx.execute(&sql, rusqlite::params_from_iter(params)).unwrap();
                    }
                }
                tx.commit().unwrap();
            },
            BatchSize::SmallInput,
        )
    });

    group.finish();
}

criterion_group!(benches, bench_move_strategies);
criterion_main!(benches);
