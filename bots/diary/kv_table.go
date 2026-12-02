package main

import (
	"strings"

	"github.com/ametas/anime-digest/libs/go/spa"
)

// kvTable — экран «заголовок и строки ключ/значение»: таблица Rich (заголовок на всю ширину, подпись слева, значение справа) и тот же
// текст для клиентов без Rich. Единое место такой раскладки: экраны друга, настроек друзей и уведомлений тайтла собираются через неё.
type kvTable struct {
	Head string
	Rows [][2]string
}

// Add добавляет строку; пустое значение пропускается целиком, чтобы условные строки не плодили ветвлений у вызывающего.
func (t *kvTable) Add(key, value string) {
	if value == "" {
		return
	}
	t.Rows = append(t.Rows, [2]string{key, value})
}

// Rich — таблица Rich HTML.
func (t kvTable) Rich() string {
	rows := [][]spa.RichCell{{{Text: t.Head, Colspan: 2, Header: true, Align: "left"}}}
	for _, r := range t.Rows {
		rows = append(rows, []spa.RichCell{{Text: r[0], Align: "left"}, {Text: r[1], Align: "left"}})
	}
	return spa.RichTable(rows...)
}

// Text — те же строки обычным текстом.
func (t kvTable) Text() string {
	lines := []string{t.Head}
	for _, r := range t.Rows {
		lines = append(lines, r[0]+": "+r[1])
	}
	return strings.Join(lines, "\n")
}

// toggleButton — кнопка-выключатель: эмодзи состояния в подписи, включённый — зелёный. Данные несут целевое значение (повторный тап безопасен):
// у включённого — выключить (setOff), у выключенного — включить (setOn).
func toggleButton(label string, on bool, setOn, setOff string) Button {
	if on {
		return Button{Text: toggleIcon(true) + " " + label, Data: setOff, Style: styleSuccess}
	}
	return Button{Text: toggleIcon(false) + " " + label, Data: setOn}
}
