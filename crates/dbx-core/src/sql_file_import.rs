use std::time::Instant;

use tokio_util::sync::CancellationToken;

use crate::connection::AppState;
use crate::models::connection::DatabaseType;
use crate::query::execute_sql_statement;
use crate::sql::{
    optimize_sql_file_import_statements, sql_file_failure_sql, statement_summary, SqlFileImportPlanner,
    SqlFileImportStatement, SqlFileImportStatementKind, SqlFileProgress, SqlFileRequest, SqlFileStatementFailure,
    SqlFileStatus, SqlParsingOptions, SqlStatementSplitter,
};

#[derive(Debug, Clone)]
struct SqlFileImportTarget {
    db_type: DatabaseType,
    driver_profile: Option<String>,
}

#[derive(Debug)]
struct StatementErrorDecision {
    progress: Vec<SqlFileProgress>,
    failure_count: usize,
    result: Result<bool, String>,
}

pub async fn execute_sql_file_content(
    state: &AppState,
    request: &SqlFileRequest,
    file_content: &str,
    token: CancellationToken,
    started_at: Instant,
    mut emit: impl FnMut(SqlFileProgress),
) -> Result<(), String> {
    let mut statement_index = 0;
    let mut success_count = 0;
    let mut failure_count = 0;
    let mut affected_rows = 0;
    let mut failures: Vec<SqlFileStatementFailure> = Vec::new();

    let import_target = sql_file_import_target(state, &request.connection_id).await;
    let options =
        import_target.as_ref().map(|target| SqlParsingOptions::for_database_type(target.db_type)).unwrap_or_default();
    let mut splitter = SqlStatementSplitter::with_options(options);
    let mut statements = splitter.push_chunk(file_content);
    statements.extend(splitter.finish());
    let statement_total = Some(statements.len());
    let mut emit = |progress: SqlFileProgress| {
        emit(attach_sql_file_statement_total(progress, statement_total));
    };

    let planned_statements = optimize_sql_file_import_statements(
        &statements,
        import_target.as_ref().map(|target| target.db_type),
        import_target.as_ref().and_then(|target| target.driver_profile.as_deref()),
    );

    for planned_statement in planned_statements {
        if token.is_cancelled() {
            emit(
                sql_file_progress(
                    &request.execution_id,
                    SqlFileStatus::Cancelled,
                    statement_index,
                    success_count,
                    failure_count,
                    affected_rows,
                    started_at,
                    "",
                    None,
                )
                .with_failures(&failures),
            );
            return Ok(());
        }

        let next_statement_index = statement_index + planned_statement.source_statement_count;
        if execute_statement_with_progress(
            state,
            request,
            &token,
            started_at,
            next_statement_index,
            &planned_statement,
            &mut success_count,
            &mut failure_count,
            &mut affected_rows,
            &mut failures,
            &mut emit,
        )
        .await?
        {
            return Ok(());
        }
        statement_index = next_statement_index;
    }

    emit(
        sql_file_progress(
            &request.execution_id,
            SqlFileStatus::Done,
            statement_index,
            success_count,
            failure_count,
            affected_rows,
            started_at,
            "",
            None,
        )
        .with_failures(&failures),
    );
    Ok(())
}

pub struct SqlFileExecutionState {
    splitter: SqlStatementSplitter,
    planner: SqlFileImportPlanner,
    statement_index: usize,
    success_count: usize,
    failure_count: usize,
    affected_rows: u64,
    failures: Vec<SqlFileStatementFailure>,
}

impl SqlFileExecutionState {
    fn new(import_target: Option<&SqlFileImportTarget>) -> Self {
        let options =
            import_target.map(|target| SqlParsingOptions::for_database_type(target.db_type)).unwrap_or_default();
        Self {
            splitter: SqlStatementSplitter::with_options(options),
            planner: SqlFileImportPlanner::new(
                import_target.map(|target| target.db_type),
                import_target.and_then(|target| target.driver_profile.as_deref()),
            ),
            statement_index: 0,
            success_count: 0,
            failure_count: 0,
            affected_rows: 0,
            failures: Vec::new(),
        }
    }
}

pub async fn begin_sql_file_execution(state: &AppState, request: &SqlFileRequest) -> SqlFileExecutionState {
    let import_target = sql_file_import_target(state, &request.connection_id).await;
    SqlFileExecutionState::new(import_target.as_ref())
}

pub async fn execute_sql_file_chunk(
    state: &AppState,
    request: &SqlFileRequest,
    token: &CancellationToken,
    started_at: Instant,
    execution: &mut SqlFileExecutionState,
    chunk: &str,
    emit: &mut impl FnMut(SqlFileProgress),
) -> Result<bool, String> {
    let statements = execution.splitter.push_chunk(chunk);
    let planned_statements = execution.planner.push_statements(statements);
    execute_planned_statements(state, request, token, started_at, execution, planned_statements, emit).await
}

pub async fn finish_sql_file_execution(
    state: &AppState,
    request: &SqlFileRequest,
    token: &CancellationToken,
    started_at: Instant,
    execution: &mut SqlFileExecutionState,
    emit: &mut impl FnMut(SqlFileProgress),
) -> Result<(), String> {
    let splitter = std::mem::take(&mut execution.splitter);
    let mut planned_statements = execution.planner.push_statements(splitter.finish());
    planned_statements.extend(execution.planner.finish());
    if execute_planned_statements(state, request, token, started_at, execution, planned_statements, emit).await? {
        return Ok(());
    }

    emit(
        sql_file_progress(
            &request.execution_id,
            SqlFileStatus::Done,
            execution.statement_index,
            execution.success_count,
            execution.failure_count,
            execution.affected_rows,
            started_at,
            "",
            None,
        )
        .with_failures(&execution.failures),
    );
    Ok(())
}

async fn execute_planned_statements(
    state: &AppState,
    request: &SqlFileRequest,
    token: &CancellationToken,
    started_at: Instant,
    execution: &mut SqlFileExecutionState,
    planned_statements: Vec<SqlFileImportStatement>,
    emit: &mut impl FnMut(SqlFileProgress),
) -> Result<bool, String> {
    for planned_statement in planned_statements {
        if token.is_cancelled() {
            emit(
                sql_file_progress(
                    &request.execution_id,
                    SqlFileStatus::Cancelled,
                    execution.statement_index,
                    execution.success_count,
                    execution.failure_count,
                    execution.affected_rows,
                    started_at,
                    "",
                    None,
                )
                .with_failures(&execution.failures),
            );
            return Ok(true);
        }

        let next_statement_index = execution.statement_index + planned_statement.source_statement_count;
        if execute_statement_with_progress(
            state,
            request,
            token,
            started_at,
            next_statement_index,
            &planned_statement,
            &mut execution.success_count,
            &mut execution.failure_count,
            &mut execution.affected_rows,
            &mut execution.failures,
            emit,
        )
        .await?
        {
            return Ok(true);
        }
        execution.statement_index = next_statement_index;
    }

    Ok(false)
}

#[allow(clippy::too_many_arguments)]
pub fn sql_file_progress(
    execution_id: &str,
    status: SqlFileStatus,
    statement_index: usize,
    success_count: usize,
    failure_count: usize,
    affected_rows: u64,
    started_at: Instant,
    statement_summary: &str,
    error: Option<String>,
) -> SqlFileProgress {
    SqlFileProgress {
        execution_id: execution_id.to_string(),
        status,
        statement_index,
        success_count,
        failure_count,
        affected_rows,
        elapsed_ms: started_at.elapsed().as_millis(),
        statement_summary: statement_summary.to_string(),
        error,
        statement_total: None,
        failures: Vec::new(),
    }
}

pub fn sql_file_error_progress(execution_id: &str, started_at: Instant, error: String) -> SqlFileProgress {
    sql_file_progress(execution_id, SqlFileStatus::Error, 0, 0, 0, 0, started_at, "", Some(error))
}

pub fn attach_sql_file_statement_total(
    mut progress: SqlFileProgress,
    statement_total: Option<usize>,
) -> SqlFileProgress {
    if progress.statement_total.is_none() {
        progress.statement_total = statement_total;
    }
    progress
}

pub fn count_sql_statements(text: &str, options: SqlParsingOptions) -> usize {
    let mut splitter = SqlStatementSplitter::with_options(options);
    splitter.push_chunk(text).len() + splitter.finish().len()
}

pub async fn count_sql_file_statements(path: &std::path::Path, options: SqlParsingOptions) -> Result<usize, String> {
    use tokio::io::AsyncReadExt;
    let mut file = tokio::fs::File::open(path).await.map_err(|e| e.to_string())?;
    let mut decoder = crate::sql::SqlFileTextDecoder::default();
    let mut splitter = SqlStatementSplitter::with_options(options);
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut total = 0usize;
    loop {
        let read = file.read(&mut buffer).await.map_err(|e| e.to_string())?;
        let last = read == 0;
        let chunk = decoder.push_bytes(&buffer[..read], last)?;
        if !chunk.is_empty() {
            total += splitter.push_chunk(&chunk).len();
        }
        if last {
            total += splitter.finish().len();
            break;
        }
    }
    Ok(total)
}

pub async fn sql_file_parsing_options(state: &AppState, connection_id: &str) -> SqlParsingOptions {
    sql_file_import_target(state, connection_id)
        .await
        .map(|target| SqlParsingOptions::for_database_type(target.db_type))
        .unwrap_or_default()
}

async fn sql_file_import_target(state: &AppState, connection_id: &str) -> Option<SqlFileImportTarget> {
    let configs = state.configs.read().await;
    configs
        .get(connection_id)
        .map(|config| SqlFileImportTarget { db_type: config.db_type, driver_profile: config.driver_profile.clone() })
}

#[allow(clippy::too_many_arguments)]
async fn execute_statement_with_progress(
    state: &AppState,
    request: &SqlFileRequest,
    token: &CancellationToken,
    started_at: Instant,
    statement_index: usize,
    statement: &SqlFileImportStatement,
    success_count: &mut usize,
    failure_count: &mut usize,
    affected_rows: &mut u64,
    failures: &mut Vec<SqlFileStatementFailure>,
    emit: &mut impl FnMut(SqlFileProgress),
) -> Result<bool, String> {
    if token.is_cancelled() {
        let summary = statement_summary(&statement.sql);
        emit(
            sql_file_progress(
                &request.execution_id,
                SqlFileStatus::Cancelled,
                statement_index,
                *success_count,
                *failure_count,
                *affected_rows,
                started_at,
                &summary,
                None,
            )
            .with_failures(failures),
        );
        return Ok(true);
    }

    if statement.kind == SqlFileImportStatementKind::Skip {
        let summary = statement_summary(&statement.sql);
        emit(sql_file_progress(
            &request.execution_id,
            SqlFileStatus::Running,
            statement_index,
            *success_count,
            *failure_count,
            *affected_rows,
            started_at,
            &summary,
            None,
        ));
        *success_count += statement.source_statement_count;
        emit(sql_file_progress(
            &request.execution_id,
            SqlFileStatus::StatementDone,
            statement_index,
            *success_count,
            *failure_count,
            *affected_rows,
            started_at,
            &summary,
            None,
        ));
        return Ok(false);
    }

    let summary = statement_summary(&statement.sql);
    emit(sql_file_progress(
        &request.execution_id,
        SqlFileStatus::Running,
        statement_index,
        *success_count,
        *failure_count,
        *affected_rows,
        started_at,
        &summary,
        None,
    ));

    match execute_sql_statement(
        state,
        &request.connection_id,
        &request.database,
        &statement.sql,
        None,
        Some(token.clone()),
    )
    .await
    {
        Ok(result) => {
            *success_count += statement.source_statement_count;
            *affected_rows += result.affected_rows;
            emit(sql_file_progress(
                &request.execution_id,
                SqlFileStatus::StatementDone,
                statement_index,
                *success_count,
                *failure_count,
                *affected_rows,
                started_at,
                &summary,
                None,
            ));
            Ok(false)
        }
        Err(error) => {
            if statement.source_statement_count > 1 && !token.is_cancelled() {
                return execute_merged_statement_fallback_with_progress(
                    state,
                    request,
                    token,
                    started_at,
                    statement_index + 1 - statement.source_statement_count,
                    statement,
                    success_count,
                    failure_count,
                    affected_rows,
                    failures,
                    emit,
                )
                .await;
            }

            let decision = statement_error_decision(
                &request.execution_id,
                token,
                request.continue_on_error,
                started_at,
                statement_index,
                *success_count,
                *failure_count,
                *affected_rows,
                &summary,
                &statement.sql,
                error,
                failures,
            );

            *failure_count = decision.failure_count;
            for progress in decision.progress {
                emit(progress);
            }
            decision.result
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn execute_merged_statement_fallback_with_progress(
    state: &AppState,
    request: &SqlFileRequest,
    token: &CancellationToken,
    started_at: Instant,
    first_statement_index: usize,
    statement: &SqlFileImportStatement,
    success_count: &mut usize,
    failure_count: &mut usize,
    affected_rows: &mut u64,
    failures: &mut Vec<SqlFileStatementFailure>,
    emit: &mut impl FnMut(SqlFileProgress),
) -> Result<bool, String> {
    for (offset, source_sql) in statement.source_sqls.iter().enumerate() {
        let statement_index = first_statement_index + offset;
        if token.is_cancelled() {
            emit(
                sql_file_progress(
                    &request.execution_id,
                    SqlFileStatus::Cancelled,
                    statement_index,
                    *success_count,
                    *failure_count,
                    *affected_rows,
                    started_at,
                    &statement_summary(source_sql),
                    None,
                )
                .with_failures(failures),
            );
            return Ok(true);
        }

        let summary = statement_summary(source_sql);
        emit(sql_file_progress(
            &request.execution_id,
            SqlFileStatus::Running,
            statement_index,
            *success_count,
            *failure_count,
            *affected_rows,
            started_at,
            &summary,
            None,
        ));

        match execute_sql_statement(
            state,
            &request.connection_id,
            &request.database,
            source_sql,
            None,
            Some(token.clone()),
        )
        .await
        {
            Ok(result) => {
                *success_count += 1;
                *affected_rows += result.affected_rows;
                emit(sql_file_progress(
                    &request.execution_id,
                    SqlFileStatus::StatementDone,
                    statement_index,
                    *success_count,
                    *failure_count,
                    *affected_rows,
                    started_at,
                    &summary,
                    None,
                ));
            }
            Err(error) => {
                let decision = statement_error_decision(
                    &request.execution_id,
                    token,
                    request.continue_on_error,
                    started_at,
                    statement_index,
                    *success_count,
                    *failure_count,
                    *affected_rows,
                    &summary,
                    source_sql,
                    error,
                    failures,
                );

                *failure_count = decision.failure_count;
                for progress in decision.progress {
                    emit(progress);
                }
                if decision.result? {
                    return Ok(true);
                }
            }
        }
    }

    Ok(false)
}

#[allow(clippy::too_many_arguments)]
fn statement_error_decision(
    execution_id: &str,
    token: &CancellationToken,
    continue_on_error: bool,
    started_at: Instant,
    statement_index: usize,
    success_count: usize,
    failure_count: usize,
    affected_rows: u64,
    summary: &str,
    sql: &str,
    error: String,
    failures: &mut Vec<SqlFileStatementFailure>,
) -> StatementErrorDecision {
    if token.is_cancelled() {
        return StatementErrorDecision {
            progress: vec![sql_file_progress(
                execution_id,
                SqlFileStatus::Cancelled,
                statement_index,
                success_count,
                failure_count,
                affected_rows,
                started_at,
                summary,
                None,
            )
            .with_failures(failures)],
            failure_count,
            result: Ok(true),
        };
    }

    let failure_count = failure_count + 1;
    failures.push(SqlFileStatementFailure { statement_index, sql: sql_file_failure_sql(sql), error: error.clone() });
    let statement_failed = sql_file_progress(
        execution_id,
        SqlFileStatus::StatementFailed,
        statement_index,
        success_count,
        failure_count,
        affected_rows,
        started_at,
        summary,
        Some(error.clone()),
    )
    .with_failures(failures);

    if continue_on_error {
        return StatementErrorDecision { progress: vec![statement_failed], failure_count, result: Ok(false) };
    }

    let terminal_error = sql_file_progress(
        execution_id,
        SqlFileStatus::Error,
        statement_index,
        success_count,
        failure_count,
        affected_rows,
        started_at,
        summary,
        Some(error.clone()),
    )
    .with_failures(failures);

    StatementErrorDecision { progress: vec![statement_failed, terminal_error], failure_count, result: Err(error) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_on_error_returns_err_with_terminal_error_progress() {
        let mut failures = Vec::new();
        let decision = statement_error_decision(
            "exec-1",
            &CancellationToken::new(),
            false,
            Instant::now(),
            3,
            1,
            0,
            5,
            "bad statement",
            "CREATE TABLE t (id int)",
            "syntax error".to_string(),
            &mut failures,
        );

        assert_eq!(decision.failure_count, 1);
        assert_eq!(decision.result, Err("syntax error".to_string()));
        assert_eq!(decision.progress.len(), 2);
        assert_eq!(decision.progress[0].status, SqlFileStatus::StatementFailed);
        assert_eq!(decision.progress[1].status, SqlFileStatus::Error);
        assert_eq!(decision.progress[1].error, Some("syntax error".to_string()));
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].sql, "CREATE TABLE t (id int)");
        assert_eq!(decision.progress[1].failures, failures);
    }

    #[test]
    fn cancelled_in_flight_error_does_not_increment_failure_count() {
        let token = CancellationToken::new();
        token.cancel();

        let mut failures = Vec::new();
        let decision = statement_error_decision(
            "exec-1",
            &token,
            false,
            Instant::now(),
            2,
            1,
            4,
            9,
            "slow statement",
            "SELECT pg_sleep(30)",
            "Query canceled".to_string(),
            &mut failures,
        );

        assert_eq!(decision.failure_count, 4);
        assert_eq!(decision.result, Ok(true));
        assert_eq!(decision.progress.len(), 1);
        assert_eq!(decision.progress[0].status, SqlFileStatus::Cancelled);
        assert_eq!(decision.progress[0].failure_count, 4);
        assert_eq!(decision.progress[0].error, None);
        assert!(failures.is_empty());
        assert!(decision.progress[0].failures.is_empty());
    }

    #[test]
    fn continue_on_error_keeps_full_sql_for_every_failure() {
        let mut failures = Vec::new();
        let first = statement_error_decision(
            "exec-1",
            &CancellationToken::new(),
            true,
            Instant::now(),
            1,
            0,
            0,
            0,
            "delimiter",
            "DELIMITER $$",
            "You have an error in your SQL syntax".to_string(),
            &mut failures,
        );
        let second = statement_error_decision(
            "exec-1",
            &CancellationToken::new(),
            true,
            Instant::now(),
            2,
            0,
            first.failure_count,
            0,
            "create procedure",
            "CREATE PROCEDURE foo() BEGIN SELECT 1; END",
            "PROCEDURE already exists".to_string(),
            &mut failures,
        );

        assert_eq!(first.result, Ok(false));
        assert_eq!(second.result, Ok(false));
        assert_eq!(failures.len(), 2);
        assert_eq!(failures[0].statement_index, 1);
        assert_eq!(failures[0].sql, "DELIMITER $$");
        assert_eq!(failures[1].sql, "CREATE PROCEDURE foo() BEGIN SELECT 1; END");
        assert_eq!(second.progress[0].failures.len(), 2);
        assert_eq!(second.progress[0].failures[1].error, "PROCEDURE already exists");
    }

    #[test]
    fn progress_payload_serializes_camel_case_status() {
        let progress =
            sql_file_progress("exec-1", SqlFileStatus::StatementDone, 1, 1, 0, 3, Instant::now(), "select 1", None);

        let value = serde_json::to_value(progress).unwrap();

        assert_eq!(value["executionId"], "exec-1");
        assert_eq!(value["statementIndex"], 1);
        assert_eq!(value["successCount"], 1);
        assert_eq!(value["failureCount"], 0);
        assert_eq!(value["affectedRows"], 3);
        assert_eq!(value["statementSummary"], "select 1");
        assert_eq!(value["status"], "statementDone");
        assert!(value.get("execution_id").is_none());
        assert!(value.get("statementTotal").is_none());
    }

    #[test]
    fn counts_sql_statements_ignoring_empty_chunks() {
        assert_eq!(count_sql_statements("select 1; select 2;\n", SqlParsingOptions::default()), 2);
        assert_eq!(count_sql_statements("select 1;\n-- comment\nselect 2; select 3", SqlParsingOptions::default()), 3);
    }
}
