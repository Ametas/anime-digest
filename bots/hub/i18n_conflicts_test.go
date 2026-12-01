package main

import (
	"testing"

	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Один ключ текста — одно значение: иначе побеждает тот файл, чей init выполнился позже, и экран тихо показывает чужой текст.
func TestNoI18nKeyIsRegisteredTwiceWithDifferentText(t *testing.T) {
	if c := i18n.Conflicts(); len(c) != 0 {
		t.Errorf("ключи с двумя разными значениями: %v", c)
	}
}
