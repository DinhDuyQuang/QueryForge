export interface ThemeTokens {
  bgApp: string;
  bgPanel: string;
  bgElevated: string;
  bgHover: string;
  bgActive: string;
  fgDefault: string;
  fgMuted: string;
  fgOnAccent: string;
  border: string;
  borderStrong: string;
  accent: string;
  accentHover: string;
  danger: string;
  warning: string;
  success: string;
  info: string;
  selection: string;
  gridRowAlt: string;
  syntaxKeyword: string;
  syntaxIdentifier: string;
  syntaxString: string;
  syntaxNumber: string;
  syntaxComment: string;
  syntaxOperator: string;
  syntaxFunction: string;
  syntaxVariable: string;
}

export interface ThemeDefinition {
  id: string;
  name: string;
  appearance: 'dark' | 'light';
  tokens: ThemeTokens;
}
