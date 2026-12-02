export interface Prompt {
  id: string;
  title: string;
  body: string;
  description: string;
  category: string;
  scene: "text" | "image";
  tags: string[];
  favorite: boolean;
  archived: boolean;
  created_at: string;
  updated_at: string;
  revision: number;
}
export interface Version {
  id?: string;
  revision: number;
  body: string;
  title?: string;
  created_at: string;
  [key: string]: unknown;
}
export interface Run {
  id: string;
  prompt_id: string;
  output?: string;
  response?: string;
  created_at: string;
  [key: string]: unknown;
}
export interface Provider {
  id?: string;
  name?: string;
  base_url: string;
  model: string;
  api_key?: string;
  [key: string]: unknown;
}
