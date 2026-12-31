package main

import "github.com/ametas/anime-digest/libs/go/i18n"

// Английские тексты хаба. Те же ключи и подстановки, что в texts.go. Нет перевода только у того, что видит команда поддержки (`teamKeys` в тесте):
// группа поддержки русская.
func init() {
	i18n.Register("en", map[string]string{
		// навигация
		"hub.menu_title":   "Anime bots hub\n\nYour plan, payment, invitations and general settings live here. Pick a section:",
		"hub.from_bot":     "You came from the “{bot}” bot.",
		"hub.btn_bots":     "🤖 My bots",
		"hub.btn_plan":     "📋 My plan",
		"hub.btn_pro":      "⭐ Pro",
		"hub.btn_friends":  "👥 Friends",
		"hub.btn_settings": "⚙️ Settings",
		"hub.btn_help":     "❓ Help",
		"hub.btn_back":     "← Back",
		"hub.btn_app":      "📱 Open the app",
		"hub.btn_menu":     "← Menu",
		"hub.unknown":      "I didn't get that. Open the menu: /menu",

		// боты
		"hub.bots_title": "Our bots:",
		"hub.bots_line":  "• {name}{description}",
		"hub.bots_empty": "No bots available yet.",

		// тариф
		"hub.plan_title":     "📋 Your plan: {plan}",
		"hub.plan_until":     "Active until {date}.",
		"hub.plan_perpetual": "No end date.",
		"hub.plan_auto_on":   "Auto-renewal is on.",
		"hub.plan_auto_off":  "Auto-renewal is off: after this date you'll be on Free.",
		"hub.plan_free_hint": "Get Pro to lift the limits.",
		"hub.plan_limits":    "Limits and features:",
		"hub.feature_line":   "• {name}: {value}",
		"hub.val_unlimited":  "unlimited",
		"hub.val_off":        "not included",
		"hub.val_on":         "included",
		"hub.val_used_of":    "{used} of {limit}",
		"hub.val_used":       "{used} used",
		"hub.btn_cancel":     "Cancel auto-renewal",
		"hub.btn_resume":     "Resume auto-renewal",

		// Pro и оплата
		"hub.pro_title":      "⭐ Pro",
		"hub.pro_none":       "Paid plans aren't available yet.",
		"hub.pro_plan_head":  "{name}: {price} ⭐ for {days} days",
		"hub.pro_auto":       "The subscription renews automatically; you can cancel any time in “My plan”.",
		"hub.pro_features":   "What you get:",
		"hub.pro_already":    "✅ You already have {plan}.",
		"hub.btn_buy":        "Get {name} for {price} ⭐",
		"hub.btn_pay":        "⭐ Pay {price}",
		"hub.invoice_ready":  "Your {name} invoice is ready: {price} ⭐ for {days} days. Tap “Pay”. The link works for about an hour.",
		"hub.invoice_title":  "{name} for {days} days",
		"hub.invoice_desc":   "{name} subscription: higher limits in all our bots. Renews automatically, cancel any time.",
		"hub.invoice_label":  "{name}",
		"hub.err_invoice":    "Couldn't create the invoice, try again in a minute.",
		"hub.err_subscribed": "You're already subscribed. You can manage the subscription in “My plan”.",
		"hub.err_plan":       "This plan isn't available right now.",
		"hub.err_generic":    "Something went wrong, try again later.",

		// pre-checkout (причины отказа от API)
		"hub.pc_payload_invalid":    "This invoice isn't valid. Open the payment in the hub again.",
		"hub.pc_user_mismatch":      "This invoice was issued to someone else.",
		"hub.pc_plan_unavailable":   "This plan isn't available.",
		"hub.pc_currency_mismatch":  "The invoice is in the wrong currency.",
		"hub.pc_amount_mismatch":    "The invoice amount doesn't match the plan. Open the payment again.",
		"hub.pc_payload_expired":    "This invoice has expired. Open the payment in the hub again.",
		"hub.pc_price_changed":      "The price of this plan has changed. Open the payment again.",
		"hub.pc_already_subscribed": "You're already subscribed.",
		"hub.pc_temporary":          "Temporary error, you haven't been charged. Try again in a minute.",

		// результат оплаты
		"hub.paid_first":     "✅ Pro is active until {date}.\nAuto-renewal is on: you can cancel it in “My plan”. Pro limits already work in all bots.",
		"hub.paid_renewed":   "🔁 Your subscription is renewed until {date}.",
		"hub.paid_once":      "✅ Pro is active until {date}. Pro limits already work in all bots.",
		"hub.paid_forever":   "✅ Pro is active with no end date. Pro limits already work in all bots.",
		"hub.paid_pending":   "Payment received. Your subscription will start within a few minutes, we'll let you know.",
		"hub.paid_manual":    "Payment received, but we couldn't match it automatically. Please write to support: /paysupport.",
		"hub.sub_failed":     "Your subscription couldn't be renewed: check your Stars balance. You keep access until the end of the paid period.",
		"hub.cancel_confirm": "Turn off auto-renewal? You'll keep Pro until {date}, then switch to Free.",
		"hub.btn_cancel_yes": "Yes, turn it off",
		"hub.cancel_done":    "Auto-renewal is off.",
		"hub.resume_done":    "Auto-renewal is on.",
		"hub.no_sub":         "You have no active paid subscription.",
		"hub.sub_change_err": "Couldn't change auto-renewal, try again later.",

		// друзья
		"hub.friends_title":  "👥 Friends",
		"hub.friends_link":   "Your invitation link:\n{link}",
		"hub.friends_nolink": "Your invitation code: {code}\nThe full link will appear once the bot is registered.",
		"hub.friends_stats":  "Invited: {total}, paid: {paid}.",
		"hub.friends_reward": "When someone you invited pays for the first time, you get {days} days of {plan}.",

		// настройки
		"hub.settings_title":  "⚙️ Settings",
		"hub.set_tz":          "Time zone: {value}",
		"hub.set_digest":      "Digest time: {value}",
		"hub.set_quiet":       "Quiet hours: {value}",
		"hub.set_notif":       "Notifications: {value}",
		"hub.set_dubs":        "Russian dubs: {value}",
		"hub.quiet_off":       "off",
		"hub.on":              "on",
		"hub.off":             "off",
		"hub.btn_tz":          "🌍 Time zone",
		"hub.btn_digest":      "🕘 Digest time",
		"hub.btn_quiet":       "🌙 Quiet hours",
		"hub.btn_notif_on":    "🔔 Turn notifications on",
		"hub.btn_notif_off":   "🔕 Turn notifications off",
		"hub.btn_lang":        "🌐 Language / Язык",
		"hub.btn_dubs":        "🎙 Russian dubs",
		"hub.dubs_title":      "Offer Russian dubs?\n\nThis covers dubbed episodes in the schedule, alerts about them, the player and Russian sources.",
		"hub.dubs_auto":       "Follow the language",
		"hub.dubs_ru":         "Show",
		"hub.dubs_none":       "Don't show",
		"hub.tz_title":        "Pick your time zone or type its IANA name (for example, Europe/Berlin):",
		"hub.btn_tz_other":    "✏️ Type it in",
		"hub.tz_prompt":       "Type the name of your time zone, for example Europe/Berlin or Asia/Tokyo.",
		"hub.tz_bad":          "I don't know this time zone. Example: Europe/Berlin. Try again or open /menu.",
		"hub.tz_saved":        "Time zone saved: {tz}",
		"hub.digest_title":    "When should the daily digest arrive?",
		"hub.quiet_title":     "When should we not disturb you?",
		"hub.btn_quiet_off":   "Turn quiet hours off",
		"hub.lang_title":      "Interface language:",
		"hub.saved":           "Saved",
		"hub.settings_failed": "Couldn't save your settings, try again later.",

		// поддержка: личка
		"hub.btn_support":        "💬 Support",
		"hub.support_prompt":     "💬 Support\nTell us what happened or what you'd like to know. Several messages are fine, and so are screenshots.\n\nWe'll answer right here in this chat.",
		"hub.support_prompt_pay": "💳 Payment or refund question\nTell us what happened. If you have a payment ID, include it.\n\nWe'll answer right here in this chat.",
		"hub.support_offer":      "💬 Send this to support?\nWe'll pass your message above to the team. The answer will come here.",
		"hub.btn_support_send":   "Send",
		"hub.support_sent":       "✅ Support has your message\nWe'll answer here in this chat. If you remember anything else, just send another message.",
		"hub.support_delivered":  "✅ Support has your message\nWe've added it to your question. We'll answer here.",
		"hub.support_spam":       "Message not sent\nSupport no longer accepts messages from you.",
		"hub.support_many":       "Message not sent\nToo many messages in a row. We have the earlier ones, you can continue later.",
		"hub.support_failed":     "Message not sent\nSomething broke on our side. Try again in a few minutes.",
		"hub.support_answer":     "💬 Support's answer",
		"hub.btn_support_reply":  "Reply to support",

		// справка и требования Telegram к платежам
		"hub.help":            "The hub is one place for your plan, payment and settings in all our bots.\n\nCommands:\n/menu: main menu\n/paysupport: payment and refund questions\n/terms: payment terms\n/help: this help",
		"hub.help_support":    "/support: write to support",
		"hub.paysupport":      "For payment and refund questions, write to {contact}. Include the payment ID if you have it.",
		"hub.paysupport_none": "For payment and refund questions, write to the bot's administrator. Include the payment ID if you have it.",
		"hub.terms_url":       "Payment terms: {url}",
		"hub.terms_default":   "You pay in Telegram Stars (⭐). The subscription renews automatically every 30 days; you can cancel it any time in “My plan” or in your Telegram subscription settings. Refunds are available on request through support (/paysupport).\n\n(Temporary text: the legal terms haven't been approved yet.)",

		// реестр ботов: в базе названия русские, у других языков они здесь (botWords)
		"hub.bot_hub_name":   "Hub",
		"hub.bot_hub_desc":   "Plan, payment, friends and general settings",
		"hub.bot_diary_name": "Watch diary",
		"hub.bot_diary_desc": "Keeps track of the anime you watch",
	})
}
