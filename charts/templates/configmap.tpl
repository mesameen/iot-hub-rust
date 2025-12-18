{{- if .Values.config }}
apiVersion: v1
kind: ConfigMap
metadata:
  name: {{ .Release.Name }}
data:
  {{- range .Values.config }}
  {{ .filename }}: |
    {{ .content | nindent 4 }}
  {{- end }}
{{- end }}
