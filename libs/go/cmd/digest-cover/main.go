// Утилита подготовки JPEG для фоновой задачи API. В stdout пишем только изображение.
package main

import (
	"log"
	"os"

	"github.com/ametas/anime-digest/libs/go/digestcover"
)

func main() {
	if len(os.Args) != 3 {
		log.Fatal("expected author and date")
	}
	data, err := digestcover.Render(os.Args[1], os.Args[2])
	if err != nil {
		log.Fatal(err)
	}
	if _, err = os.Stdout.Write(data); err != nil {
		log.Fatal(err)
	}
}
