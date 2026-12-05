// Explicações curtas de cada opção, em linguagem simples.

export const AJUDA: Record<string, string> = {
  polling: "Quantas vezes por segundo o mouse avisa o computador onde está. Mais alto deixa o cursor mais fluido e gasta mais bateria e processador.",
  lod: "Altura em que o sensor para de ler quando você levanta o mouse. Mais baixo evita que o cursor ande ao reposicionar o mouse no mousepad.",
  debounce: "Tempo que o botão espera antes de aceitar outro clique. Se aparecer clique duplo sem você querer, aumente um pouco. Confira na aba Teste.",
  sono: "Sem uso por esse tempo, o mouse dorme para poupar bateria. Ele acorda quando você mexe ou clica.",
  sono_nunca: "O mouse nunca dorme sozinho: a bateria acaba bem mais rápido, mesmo parado.",
  angulo: "Gira o eixo do sensor. Use se, ao riscar reto para o lado, o cursor sobe ou desce.",
  motion_sync: "Alinha a leitura do sensor com o envio para o computador. O movimento fica mais regular, com um atraso de fração de milissegundo.",
  alta_velocidade: "Sensor sempre no modo de maior desempenho. Responde mais rápido e gasta mais bateria.",
  turbo: "Trava o sensor em 20 mil quadros por segundo, o máximo. Menos atraso, mais consumo. Só funciona com o modo de alta velocidade ligado.",
  ripple: "Filtra o tremido do sensor em DPI muito alto. Pode deixar o movimento levemente mais 'mole'.",
  snap: "Endireita movimentos quase retos. Ajuda a desenhar linhas; atrapalha a mira em jogos.",
  combinacao: "Atalhos de fábrica feitos apertando botões juntos no mouse, como parear o receptor de novo ou trocar entre 1K e 8K. Desligado, esses atalhos não fazem nada — evita trocar algo sem querer.",
  dpi_xy: "Permite um DPI diferente na horizontal e na vertical.",
};
