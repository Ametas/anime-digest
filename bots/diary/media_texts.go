package main

import "github.com/ametas/anime-digest/libs/go/i18n"

// Тексты раздела «Манга». Ключ с `_manga` — вариант обычного ключа для манги (`words` в media.go), остальное есть только у неё.
func init() {
	i18n.Register("ru", map[string]string{
		"diary.media_anime":  "Аниме",
		"diary.media_manga":  "Манга",
		"diary.btn_my_manga": ":list: Моя манга ({total})",
		// статусы, виды и выход
		"diary.status_watching_manga":  "Читаю",
		"diary.status_completed_manga": "Прочитано",
		"diary.kind_manga":             "Манга",
		"diary.kind_manhwa":            "Манхва",
		"diary.kind_manhua":            "Маньхуа",
		"diary.kind_light_novel":       "Ранобэ",
		"diary.kind_novel":             "Новелла",
		"diary.kind_one_shot":          "Ваншот",
		"diary.kind_doujin":            "Додзинси",
		"diary.rel_released_manga":     "завершена",
		"diary.rel_paused":             "приостановлена",
		"diary.rel_discontinued":       "прекращена",
		// карточка
		"diary.card_chapters":          "{total} гл.",
		"diary.card_volumes":           "{total} т.",
		"diary.card_progress_manga":    "Главы: {bar}",
		"diary.card_progress_volumes":  "Тома: {bar}",
		"diary.row_progress_manga":     "Главы",
		"diary.row_volumes":            "Тома",
		"diary.btn_episode_manga":      "Глава",
		"diary.btn_watched_manga":      "Прочитано",
		"diary.btn_minus_volume":       "−1 том",
		"diary.btn_volume":             "Том",
		"diary.btn_plus_volume":        "+1 том",
		"diary.btn_add_watching_manga": ":book: Читаю",
		"diary.completed_manga":        ":party: Дочитали! Поставьте оценку:",
		"diary.confirm_reset_manga":    "Сбросить главы «{name}» до нуля? Оценка, заметка и тома останутся.",
		"diary.episode_prompt_manga":   "На какой главе вы остановились? Введите число от 0 до {max}.",
		"diary.episode_prompt_open":    "На какой главе вы остановились? Введите число.",
		"diary.volume_prompt":          "На каком томе вы остановились? Введите число от 0 до {max}.",
		"diary.volume_prompt_open":     "На каком томе вы остановились? Введите число.",
		"diary.err_no_episode_manga":   "Столько глав или томов здесь нет.",
		"diary.link_menu_manga":        "Где читаете «{name}»\n\n{url}\n\n{status}",
		"diary.link_prompt_manga":      "Пришлите ссылку на сайт или страницу, где вы читаете «{name}». Сохраню сразу; новые сайты проверяют модераторы.",
		// статистика
		"diary.stats_l_episodes_manga": "Глав",
		"diary.stats_l_volumes":        "Томов",
		"diary.stats_no_genres_manga":  "Жанры появятся, когда вы начнёте читать.",
		"diary.stats_empty_manga":      "Здесь пока нечего считать. Добавьте мангу и отмечайте главы.",
		"diary.stats_episodes_manga":   "Прочитано глав: {episodes}",
		"diary.stats_volumes":          "Прочитано томов: {volumes}",
		// импорт
		"diary.btn_src_manga":        ":list: Манга с Shikimori",
		"diary.import_nick_manga":    "Введите ваш ник на Shikimori. Профиль и список должны быть открыты. Перенесу мангу и ранобэ: статусы, главы, тома, оценки и заметки. То, что уже есть в дневнике, не перезапишу; 18+, яой и юри пропущу.",
		"diary.import_running_manga": ":import: Импорт манги из {source} · {nick}",
		"diary.import_done_manga":    ":ok: Манга перенесена · {nick}",
		// уведомления о главах
		"diary.notify_row_series_manga":   ":notify: Выход глав",
		"diary.btn_notify_series_manga":   ":book: Выход глав",
		"diary.notify_row_latest":         ":book: Последняя",
		"diary.notify_row_finished_manga": "завершена, новых глав не будет",
		"diary.notify_chapters_none":      "официальных глав на английском пока не видели",
		"diary.notify_chapters_note":      "Сообщу, когда глава официально выйдет на английском. Русских переводов и точных дат заранее у меня нет. Данные: MangaUpdates.",
		"diary.notify_series_one_manga":   "глава {n}",
		"diary.notify_series_many_manga":  "главы {n}",
		"diary.notify_released_0_manga":   ":party: Новое чтение! «{name}», {series}: на английском уже можно открывать.",
		"diary.notify_released_1_manga":   ":boom: Дождались: «{name}», {series}, на английском. Читай скорее, пока без спойлеров!",
		"diary.notify_released_2_manga":   ":sparkles: «{name}»: {series} уже на английском. Приятного чтения! :book:",
		"diary.notify_reminder_manga":     ":wave: «{name}» закончилась, а глава {episode} у тебя так и не отмечена. Загляни в дневник: отметь прочитанное и поставь оценку.",
	})
}
