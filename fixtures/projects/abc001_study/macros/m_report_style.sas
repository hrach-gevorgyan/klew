/*---------------------------------------------------------------------------
  m_report_style.sas — ODS style and column templates. Level 3.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "macros/m_report_titles.sas";

%macro style_open(dest=rtf, file=);
   ods listing close;
   ods escapechar = "^";
   ods &dest file = "&outpath./&file..&dest" style=journal;
%mend style_open;

%macro style_close(dest=rtf);
   ods &dest close;
   ods listing;
   title; footnote;
%mend style_close;

/* The column widths every table in this study shares. */
%macro std_columns();
   define column trtcol / display "Treatment" style(column)=[width=2.2in
                          just=left] style(header)=[just=left];
   define column statcol / display "Statistic" style(column)=[width=1.4in];
   define column valcol  / display "Value"     style(column)=[width=1.0in
                          just=center];
%mend std_columns;
