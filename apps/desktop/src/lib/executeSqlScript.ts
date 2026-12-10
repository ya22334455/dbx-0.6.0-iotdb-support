import * as api from "./api";
import { splitExecutableSqlStatements } from "./schemaSyncSql";
import type { QueryResult } from "@/types/database";

export type SqlScriptFailure = { sql: string; error: string };

export type ExecuteSqlScriptOptions = {
  connectionId: string;
  database: string;
  schema?: string;
  sql?: string;
  statements?: string[];
  continueOnError?: boolean;
  onProgress?: (done: number, total: number) => void;
  isCancelled?: () => boolean;
};

export function resolveExecutableSqlStatements(sql?: string, statements?: string[]): string[] {
  if (statements?.length) {
    return statements.flatMap((statement) => splitExecutableSqlStatements(statement));
  }
  return splitExecutableSqlStatements(sql ?? "");
}

export async function executeSqlScript(options: ExecuteSqlScriptOptions): Promise<{
  statements: string[];
  executed: number;
  failures: SqlScriptFailure[];
  cancelled: boolean;
}> {
  const statements = resolveExecutableSqlStatements(options.sql, options.statements);
  const failures: SqlScriptFailure[] = [];
  let executed = 0;

  for (const statement of statements) {
    if (options.isCancelled?.()) {
      return { statements, executed, failures, cancelled: true };
    }
    try {
      await api.executeQuery(options.connectionId, options.database, statement, options.schema);
    } catch (error: any) {
      failures.push({ sql: statement, error: error?.message || String(error) });
      executed += 1;
      options.onProgress?.(executed, statements.length);
      if (!options.continueOnError) {
        return { statements, executed, failures, cancelled: false };
      }
      continue;
    }
    executed += 1;
    options.onProgress?.(executed, statements.length);
  }

  return { statements, executed, failures, cancelled: false };
}

export async function executeSqlText(
  connectionId: string,
  database: string,
  sql: string,
  schema?: string,
): Promise<QueryResult | undefined> {
  const statements = splitExecutableSqlStatements(sql);
  if (statements.length === 0) {
    throw new Error("No executable SQL statements");
  }
  let last: QueryResult | undefined;
  for (const statement of statements) {
    last = await api.executeQuery(connectionId, database, statement, schema);
  }
  return last;
}
