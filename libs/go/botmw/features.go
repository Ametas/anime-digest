package botmw

import "github.com/ametas/anime-digest/libs/go/i18n"

// Названия функций тарифа по ключу: их показывают и сообщение о лимите, и экран тарифа в хабе.
func init() {
	i18n.Register("ru", map[string]string{
		"feature.diary.max_entries":          "записи в дневнике",
		"feature.diary.max_manga_entries":    "записи манги в дневнике",
		"feature.diary.import":               "импорт списка",
		"feature.diary.dub_subscriptions":    "подписки на озвучку",
		"feature.diary.notify_subscriptions": "подписки на выход серий",
		"feature.diary.notify_custom_lead":   "своё время уведомления",
		"feature.friends.max_friends":        "друзья",
		"feature.friends.invites_day":        "приглашения друзей в сутки",
		"feature.friends.shares_day":         "рекомендации друзьям в сутки",
		"feature.recommend.ai_turns_day":     "вопросы маскоту в сутки",
	})
	i18n.Register("en", map[string]string{
		"feature.diary.max_entries":          "diary entries",
		"feature.diary.max_manga_entries":    "manga entries in the diary",
		"feature.diary.import":               "list import",
		"feature.diary.dub_subscriptions":    "dub alerts",
		"feature.diary.notify_subscriptions": "new episode alerts",
		"feature.diary.notify_custom_lead":   "your own alert time",
		"feature.friends.max_friends":        "friends",
		"feature.friends.invites_day":        "friend invitations per day",
		"feature.friends.shares_day":         "recommendations to friends per day",
		"feature.recommend.ai_turns_day":     "questions to the mascot per day",
	})
}

// FeatureName — название функции тарифа; незнакомый ключ показываем как есть.
func FeatureName(lang, key string) string {
	const prefix = "feature."
	if name := i18n.T(lang, prefix+key); name != prefix+key {
		return name
	}
	return key
}
