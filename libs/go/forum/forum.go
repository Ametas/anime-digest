// Package forum — общее для ботов, которые работают в топиках групп: что значат ошибки Telegram. Их описания не стандартизованы, поэтому
// разбор живёт в одном месте.
package forum

import "strings"

// Gone — топик удалили: его нужно создать заново.
func Gone(err error) bool { return has(err, "thread not found", "topic_deleted", "topic deleted") }

// Closed — топик закрыт: его нужно открыть.
func Closed(err error) bool { return has(err, "topic_closed", "topic closed") }

func has(err error, parts ...string) bool {
	if err == nil {
		return false
	}
	text := strings.ToLower(err.Error())
	for _, p := range parts {
		if strings.Contains(text, p) {
			return true
		}
	}
	return false
}
