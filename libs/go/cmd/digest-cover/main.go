// Утилита подготовки JPEG для фоновой задачи API. В stdout пишем только изображение.
package main

import (
	"log"
	"os"

	"github.com/ametas/anime-digest/libs/go/digestcover"
)

func main() {
	var data []byte
	var err error
	switch {
	case len(os.Args) == 6 && os.Args[1] == "--rubric":
		data, err = digestcover.Rubric(os.Args[2], [2]string{os.Args[3], os.Args[4]}, os.Args[5], digestcover.ReadPosters(os.Stdin))
	case len(os.Args) == 3:
		data, err = digestcover.Render(os.Args[1], os.Args[2])
	default:
		log.Fatal("expected author and date or --rubric author line line caption")
	}

	if err != nil {
		log.Fatal(err)
	}
	if _, err = os.Stdout.Write(data); err != nil {
		log.Fatal(err)
	}
}
