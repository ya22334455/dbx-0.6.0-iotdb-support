export type SshCommandParameterKind = "text" | "integer" | "port" | "service" | "ipv4" | "select";

export interface SshCommandParameterOption {
  label: string;
  value: string;
}

export interface SshCommandParameter {
  key: string;
  label: string;
  kind: SshCommandParameterKind;
  placeholder?: string;
  options?: SshCommandParameterOption[];
  quote?: boolean;
  min?: number;
  max?: number;
  optional?: boolean;
  group?: string;
  prefix?: string;
  suffix?: string;
}

export interface SshCommandTemplate {
  label: string;
  command: string;
  parameters?: SshCommandParameter[];
}

export type SshCommandTemplateSegment =
  | { kind: "text"; value: string }
  | { kind: "parameter"; parameter: SshCommandParameter };

export interface SshCommandOptionalCondition {
  key: string;
  label: string;
  parameterKeys: string[];
}

export function sshCommandOptionalConditionKey(parameter: SshCommandParameter): string {
  return parameter.group ? `group:${parameter.group}` : `parameter:${parameter.key}`;
}

export function listSshCommandOptionalConditions(template: SshCommandTemplate): SshCommandOptionalCondition[] {
  const conditions = new Map<string, SshCommandOptionalCondition>();
  for (const parameter of template.parameters ?? []) {
    if (!parameter.optional) continue;
    const key = sshCommandOptionalConditionKey(parameter);
    const condition = conditions.get(key);
    if (condition) {
      condition.parameterKeys.push(parameter.key);
      continue;
    }
    conditions.set(key, {
      key,
      label: parameter.label.replace(/关系$/, ""),
      parameterKeys: [parameter.key],
    });
  }
  return [...conditions.values()];
}

export function visibleSshCommandTemplateSegments(
  template: SshCommandTemplate,
  enabledOptionalConditions: ReadonlySet<string>,
): SshCommandTemplateSegment[] {
  const segments = splitSshCommandTemplate(template);
  const parameterVisible = (parameter: SshCommandParameter) =>
    !parameter.optional || enabledOptionalConditions.has(sshCommandOptionalConditionKey(parameter));

  return segments.filter((segment, index) => {
    if (segment.kind === "parameter") return parameterVisible(segment.parameter);

    const previous = segments[index - 1];
    if (
      previous?.kind === "parameter" &&
      previous.parameter.optional &&
      previous.parameter.suffix === segment.value &&
      !parameterVisible(previous.parameter)
    ) {
      return false;
    }
    const next = segments[index + 1];
    if (
      next?.kind === "parameter" &&
      next.parameter.optional &&
      next.parameter.prefix === segment.value &&
      !parameterVisible(next.parameter)
    ) {
      return false;
    }
    return true;
  });
}

export function splitSshCommandTemplate(template: SshCommandTemplate): SshCommandTemplateSegment[] {
  const parameters = template.parameters ?? [];
  if (parameters.length === 0) return [{ kind: "text", value: template.command }];

  const segments: SshCommandTemplateSegment[] = [];
  const inlineKeys = new Set<string>();
  let offset = 0;
  while (offset < template.command.length) {
    let nextParameter: SshCommandParameter | undefined;
    let nextIndex = template.command.length;
    for (const parameter of parameters) {
      const index = template.command.indexOf(`{${parameter.key}}`, offset);
      if (index >= 0 && index < nextIndex) {
        nextParameter = parameter;
        nextIndex = index;
      }
    }
    if (!nextParameter) {
      segments.push({ kind: "text", value: template.command.slice(offset) });
      break;
    }
    if (nextIndex > offset) segments.push({ kind: "text", value: template.command.slice(offset, nextIndex) });
    appendParameterSegments(segments, nextParameter);
    inlineKeys.add(nextParameter.key);
    offset = nextIndex + nextParameter.key.length + 2;
  }
  for (const parameter of parameters) {
    if (!inlineKeys.has(parameter.key)) appendParameterSegments(segments, parameter);
  }
  return segments;
}

export function sshCommandTemplateError(
  template: SshCommandTemplate,
  values: Record<string, string>,
  enabledOptionalConditions: ReadonlySet<string> = new Set(),
): string | null {
  const parameters = template.parameters ?? [];
  const activeGroups = new Set(
    parameters
      .filter((parameter) => parameter.group && values[parameter.key]?.trim())
      .map((parameter) => parameter.group as string),
  );
  for (const parameter of parameters) {
    const value = values[parameter.key]?.trim() ?? "";
    if (!value) {
      if (
        parameter.optional &&
        !enabledOptionalConditions.has(sshCommandOptionalConditionKey(parameter)) &&
        (!parameter.group || !activeGroups.has(parameter.group))
      ) {
        continue;
      }
      return `${parameter.label}不能为空`;
    }
    if (parameter.kind === "port") {
      const port = Number(value);
      if (!/^\d+$/.test(value) || !Number.isInteger(port) || port < 1 || port > 65535) {
        return `${parameter.label}必须是 1-65535`;
      }
    }
    if (parameter.kind === "integer") {
      const integer = Number(value);
      const min = parameter.min ?? Number.MIN_SAFE_INTEGER;
      const max = parameter.max ?? Number.MAX_SAFE_INTEGER;
      if (!/^\d+$/.test(value) || !Number.isSafeInteger(integer) || integer < min || integer > max) {
        if (parameter.min != null && parameter.max != null) {
          return `${parameter.label}必须是 ${parameter.min}-${parameter.max} 的整数`;
        }
        if (parameter.min != null) return `${parameter.label}必须是大于等于 ${parameter.min} 的整数`;
        if (parameter.max != null) return `${parameter.label}必须是小于等于 ${parameter.max} 的整数`;
        return `${parameter.label}必须是整数`;
      }
    }
    if (parameter.kind === "service" && !/^[A-Za-z0-9_.@:-]+$/.test(value)) {
      return `${parameter.label}格式不正确`;
    }
    if (parameter.kind === "ipv4" && !isIpv4OrCidr(value)) {
      return `${parameter.label}格式不正确`;
    }
    if (parameter.kind === "select" && !parameter.options?.some((option) => option.value === value)) {
      return `${parameter.label}无效`;
    }
  }
  return null;
}

export function renderSshCommandTemplate(
  template: SshCommandTemplate,
  values: Record<string, string>,
  preserveMissing = false,
): string {
  if (!preserveMissing) {
    const error = sshCommandTemplateError(template, values);
    if (error) throw new Error(error);
  }

  const parameters = template.parameters ?? [];
  const parameterByKey = new Map(parameters.map((parameter) => [parameter.key, parameter]));
  const inlineKeys = new Set<string>();
  let command = template.command.replace(/\{([A-Za-z0-9_]+)\}/g, (placeholder, key: string) => {
    const parameter = parameterByKey.get(key);
    if (!parameter) return placeholder;
    inlineKeys.add(key);
    return renderParameter(parameter, values, preserveMissing);
  });

  for (const parameter of parameters) {
    if (!inlineKeys.has(parameter.key)) command += renderParameter(parameter, values, preserveMissing);
  }
  return command;
}

function appendParameterSegments(segments: SshCommandTemplateSegment[], parameter: SshCommandParameter) {
  if (parameter.prefix) segments.push({ kind: "text", value: parameter.prefix });
  segments.push({ kind: "parameter", parameter });
  if (parameter.suffix) segments.push({ kind: "text", value: parameter.suffix });
}

function renderParameter(parameter: SshCommandParameter, values: Record<string, string>, preserveMissing: boolean) {
  const value = values[parameter.key]?.trim() ?? "";
  if (!value) {
    if (parameter.optional) return "";
    return preserveMissing ? `${parameter.prefix ?? ""}{${parameter.key}}${parameter.suffix ?? ""}` : "";
  }
  const quote = parameter.quote ?? parameter.kind === "text";
  const renderedValue = quote ? shellQuote(value) : value;
  return `${parameter.prefix ?? ""}${renderedValue}${parameter.suffix ?? ""}`;
}

function shellQuote(value: string) {
  return `'${value.replace(/'/g, "'\\''")}'`;
}

function isIpv4OrCidr(value: string) {
  const parts = value.split("/");
  if (parts.length > 2) return false;
  const octets = parts[0].split(".");
  if (octets.length !== 4 || octets.some((octet) => !/^\d{1,3}$/.test(octet) || Number(octet) > 255)) {
    return false;
  }
  if (parts.length === 1) return true;
  return /^\d{1,2}$/.test(parts[1]) && Number(parts[1]) <= 32;
}
