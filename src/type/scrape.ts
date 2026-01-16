export interface SiteUpsert {
  site_key: string
  name: string
  domains: string // simpan JSON string: '["domain1.com","m.domain1.com"]'
  manga_rule_json: string // JSON string untuk rule manga
  chapter_rule_json: string // JSON string untuk rule chapter
  enabled: boolean
}

export interface MangaData {
  id: string
  title: string
  cover_url: string
  chapters: ChapterData[]
}

export interface ChapterData {
  chapter_id: string
  chapter: number | string
  chapter_title?: string
  chapter_volume?: string
  group_name?: string
  language?: string
  time?: string
}
