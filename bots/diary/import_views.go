package main

import (
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// importSources — источники «по нику», которые бот предлагает на экране выбора, в порядке кнопок (действие кнопки — importSourceAction).
// Следом идёт кнопка «Из файла» (importFileSource).
var importSources = []string{"shikimori", "kitsu", "yummyanime"}

// importFileSource — код источника задачи импорта из файла (так его называет API).
const importFileSource = "file"

// importMangaSource — «источник» списка манги в ожидании ника: сам список отдаёт Shikimori, у него манга и аниме — разные списки одного профиля.
const importMangaSource = "manga"

// importTarget — раздел и источник по ожиданию ника; пустое ожидание — прежняя кнопка Shikimori.
func importTarget(arg string) (apiclient.MediaType, string) {
	switch arg {
	case importMangaSource:
		return manga, "shikimori"
	case "":
		return anime, "shikimori"
	}
	return anime, arg
}

// importSourceName — название источника для текстов (неизвестный код показывается как есть). У файла — родительный падеж: он стоит в «Импорт из …».
func importSourceName(lang, source string) string {
	switch source {
	case "shikimori":
		return "Shikimori"
	case "kitsu":
		return "Kitsu"
	case "yummyanime":
		return "YummyAnime"
	case "mal":
		return "MyAnimeList"
	case "anilist":
		return "AniList"
	case importFileSource:
		return i18n.T(lang, "diary.import_from_file")
	}
	return source
}

// importSourceAction — действие кнопки выбора источника.
func importSourceAction(source string) string {
	switch source {
	case "kitsu":
		return actImportKitsu
	case "yummyanime":
		return actImportYummy
	case importFileSource:
		return actImportFile
	}
	return actImportSrc
}

func importSourceView(lang string, sections bool) View {
	rows := [][]Button{}
	for _, src := range importSources {
		rows = append(rows, row(btn(i18n.T(lang, "diary.btn_src_"+src), importSourceAction(src))))
	}
	if sections {
		rows = append(rows, row(btn(i18n.T(lang, "diary.btn_src_manga"), actImportManga)))
	}
	rows = append(rows, row(btn(i18n.T(lang, "diary.btn_src_file"), actImportFile)))
	rows = append(rows, row(btn(i18n.T(lang, "diary.btn_src_other"), actImportHelp)))
	return View{
		Text: i18n.T(lang, "diary.import_title") + "\n\n" + i18n.T(lang, "diary.import_source"),
		Rows: rows,
	}
}

// importHelpView — как перенести список с сайтов, откуда прямого импорта нет (через Shikimori).
func importHelpView(lang string) View {
	return View{
		Text: spa.FitText(i18n.T(lang, "diary.import_other"), maxText),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_src_shikimori_go"), actImportSrc))},
	}
}

func importAskView(lang, source string) View {
	return View{
		Text: i18n.T(lang, "diary.import_nick_"+source),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_cancel"), actImport))},
	}
}

func importFinished(j *apiclient.ImportJob) bool { return j.Status == "done" || j.Status == "failed" }

// importErrorText — понятный текст кода ошибки задачи; у «<источник>_unavailable» один текст на всех, неизвестный код — общий.
// Текст для конкретного источника (`import_err_<код>_<источник>`) важнее общего: у файла «пустой список» значит другое, чем у профиля.
func importErrorText(lang, code, nick, sourceCode string) string {
	args := []any{"nick", nick, "source", importSourceName(lang, sourceCode)}
	for _, key := range []string{"diary.import_err_" + code + "_" + sourceCode, "diary.import_err_" + code} {
		if text := i18n.T(lang, key, args...); text != key {
			return text
		}
	}
	if strings.HasSuffix(code, "_unavailable") {
		return i18n.T(lang, "diary.import_err_source_unavailable", args...)
	}
	return i18n.T(lang, "diary.import_err_generic")
}

// importView — прогресс «120/340» и итоговый отчёт одной функцией: экран зависит только от состояния задачи.
func importView(lang string, j *apiclient.ImportJob, buyPro [][]Button) View {
	id := j.Id.String()
	nick := spa.Truncate(j.Username, 40)
	source := importSourceName(lang, j.Source)
	retry := importSourceAction(j.Source)
	if j.Media == manga && j.Source != importFileSource {
		retry = actImportManga
	}
	if j.Status == "failed" {
		return View{Text: spa.FitText(importErrorText(lang, derefStr(j.Error), nick, j.Source), maxText),
			Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_retry_import"), retry))}}
	}
	var lines []string
	if j.Status == "done" {
		lines = append(lines, words(lang, j.Media, "diary.import_done", "nick", nick))
	} else {
		lines = append(lines, words(lang, j.Media, "diary.import_running", "source", source, "nick", nick))
	}
	switch {
	case j.Total == 0:
		lines = append(lines, "", i18n.T(lang, "diary.import_loading"))
	default:
		bar := progressBar(j.Processed, &j.Total)
		lines = append(lines, "", i18n.T(lang, "diary.import_progress", "bar", bar))
	}
	lines = append(lines, i18n.T(lang, "diary.import_counts", "added", j.Added, "skipped", j.Skipped, "adult", j.SkippedAdult, "notfound", j.NotFound))
	rows := [][]Button{}
	if j.OverLimit > 0 {
		lines = append(lines, "", i18n.T(lang, "diary.import_over", "over", j.OverLimit), i18n.T(lang, "diary.import_over_hint"))
		rows = append(rows, buyPro...)
	}
	if j.Status == "done" {
		if j.Added > 0 {
			rows = append(rows, row(btn(i18n.T(lang, "diary.btn_my_lists"), actList, inSection(j.Media, "a"), "r", "1")))
		}
	} else {
		rows = append(rows, row(btn(i18n.T(lang, "diary.btn_refresh"), actImportRef, id)))
	}
	return View{Text: spa.FitText(strings.Join(lines, "\n"), maxText), Rows: rows}
}
