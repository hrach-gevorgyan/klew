/* cards4/datalines4 terminate on four semicolons, not one — so a line inside
   the block may itself be `;`. Handling only the two-token form truncates the
   data and then resumes tokenizing inside it. */

data raw.comments4;
   infile datalines4 dsd truncover;
   length subjid $ 12 verbatim $ 80;
   input subjid $ verbatim $;
   datalines4;
ABC-001-0001,"ended the line with a semicolon;"
ABC-001-0002,";"
ABC-001-0003,"run; quit; data x; set y; run;"
;;;;
run;

data raw.cards4_variant;
   length txt $ 40;
   input txt $;
   cards4;
;
;;
;;;
plain text
;;;;
run;

data after4;
   set raw.comments4;
run;
