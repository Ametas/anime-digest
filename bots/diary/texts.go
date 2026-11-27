package main

import "github.com/ametas/anime-digest/libs/go/i18n"

// Тексты бота. Ключи с префиксом `diary.`; язык добавляется вторым каталогом `i18n.Register("en", ...)`.
func init() {
	i18n.Register("ru", map[string]string{
		// меню
		"diary.menu_title":     "📺 Дневник просмотра",
		"diary.menu_counts":    "Всего: {total}{limit}",
		"diary.menu_limit":     " (занято {used} из {limit})",
		"diary.menu_empty":     "Пока пусто. Найдите аниме поиском и добавьте в планы или в «Смотрю».",
		"diary.btn_search":     "🔎 Поиск",
		"diary.btn_stats":      "📊 Статистика",
		"diary.btn_import":     "📥 Импорт",
		"diary.btn_settings":   "⚙️ Настройки",
		"diary.btn_menu":       "🏠 Меню",
		"diary.btn_back":       "← Назад",
		"diary.btn_all":        "Все",
		"diary.btn_retry":      "Повторить",
		"diary.btn_cancel":     "Отмена",
		"diary.btn_yes_delete": "Да, убрать",
		"diary.btn_yes_reset":  "Да, вернуть в планы",
		// статусы
		"diary.status_planned":   "Запланировано",
		"diary.status_watching":  "Смотрю",
		"diary.status_completed": "Просмотрено",
		"diary.status_on_hold":   "Отложено",
		"diary.status_dropped":   "Брошено",
		// виды и выход
		"diary.kind_tv":         "ТВ-сериал",
		"diary.kind_movie":      "Фильм",
		"diary.kind_ova":        "OVA",
		"diary.kind_ona":        "ONA",
		"diary.kind_special":    "Спешл",
		"diary.kind_tv_special": "ТВ-спешл",
		"diary.kind_music":      "Клип",
		"diary.rel_anons":       "анонс",
		"diary.rel_ongoing":     "выходит",
		"diary.rel_released":    "вышел",
		// поиск
		"diary.search_prompt": "Введите название аниме (по-русски или по-японски, опечатки не страшны):",
		"diary.search_title":  "Результаты по запросу «{q}»",
		"diary.search_empty":  "По запросу «{q}» ничего не нашлось. Попробуйте другое написание или часть названия.",
		"diary.search_stale":  "Поиск устарел. Введите название заново.",
		"diary.search_short":  "Слишком короткий запрос: нужно хотя бы 2 символа.",
		"diary.in_diary_mark": "✓ ",
		// список
		"diary.list_title":   "{status} · {count}",
		"diary.list_empty":   "В этом разделе пока ничего нет.",
		"diary.sort_recent":  "↕ Недавние",
		"diary.sort_name":    "↕ По названию",
		"diary.sort_title_r": "по недавним",
		"diary.sort_title_n": "по названию",
		"diary.page_of":      "стр. {page}",
		// карточка
		"diary.card_episodes_known":   "{total} эп.",
		"diary.card_episodes_aired":   "вышло {aired} из {total}",
		"diary.card_episodes_ongoing": "вышло {aired}",
		"diary.card_score":            "★ {score}",
		"diary.card_in_diary":         "В дневнике",
		"diary.card_status":           "Статус: {status}",
		"diary.card_progress":         "Прогресс: {bar}",
		"diary.card_rating":           "Моя оценка: {rating} / 10",
		"diary.card_note":             "Заметка: {note}",
		"diary.btn_plus_one":          "+1 серия",
		"diary.btn_status":            "Статус",
		"diary.btn_rate":              "Оценка",
		"diary.btn_note":              "Заметка",
		"diary.btn_remove":            "Убрать",
		"diary.btn_add_planned":       "В планы",
		"diary.btn_add_watching":      "Смотрю",
		// действия
		"diary.status_pick":     "Выберите статус:",
		"diary.rating_pick":     "Ваша оценка:",
		"diary.rating_clear":    "Снять оценку",
		"diary.rating_skip":     "Пропустить",
		"diary.completed":       "🎉 Досмотрели! Поставьте оценку:",
		"diary.confirm_delete":  "Убрать «{name}» из дневника? Прогресс и оценка будут потеряны.",
		"diary.confirm_planned": "Вернуть «{name}» в планы? Прогресс и оценка обнулятся.",
		"diary.note_prompt":     "Напишите заметку к «{name}» (до 1000 символов). Пустую заметку не сохраняю: чтобы убрать заметку, нажмите «Удалить заметку».",
		"diary.btn_note_clear":  "Удалить заметку",
		"diary.note_saved":      "Заметка сохранена.",
		"diary.added_toast":     "Добавлено",
		"diary.removed_toast":   "Убрано из дневника",
		"diary.note_too_long":   "Заметка длиннее 1000 символов, сократите её и отправьте снова.",
		// ошибки
		"diary.err_generic":    "Не получилось выполнить действие. Попробуйте ещё раз чуть позже.",
		"diary.err_not_found":  "Этого тайтла нет в каталоге или он недоступен.",
		"diary.err_entry_gone": "Этой записи уже нет в дневнике.",
		"diary.err_no_episode": "Следующая серия ещё не вышла.",
		"diary.err_rate_limit": "Слишком много запросов, подождите минуту.",
		"diary.stale_button":   "Кнопка устарела",
		"diary.unknown_input":  "Не понял. Откройте меню или введите название аниме для поиска.",
		// справка
		"diary.help": "Дневник просмотра\n\n" +
			"• Введите название аниме — найду и покажу карточку.\n" +
			"• В карточке: «+1 серия», статус, оценка, заметка.\n" +
			"• /list — ваши списки, /stats — статистика, /import — перенос списка из Shikimori.\n" +
			"• Общие настройки (часовой пояс, язык) — в боте-хабе.",
	})
}
