/*****************************************************************************/
/* qc_ta.sas - Independent QC of SDTM.TA, transcribed a second time         */
/* straight from Protocol Section 3/5, not derived from ta.sas.            */
/*                                                                          */
/* Typed out from the protocol table directly rather than reproducing      */
/* ta.sas's own DO-loop construction - two independent transcriptions of a  */
/* fixed design should agree on the six rows, not on how the code that      */
/* produces them is written.                                               */
/*                                                                          */
/* Full comparison, deliberately: TA is 6 rows, hand-coded from a fixed     */
/* protocol design rather than derived from subject data, so there is no   */
/* tolerance to justify and no ID to narrow the match by - every variable,  */
/* every row, exactly.                                                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

data qc.ta;
	length studyid $10 domain $2 armcd $8 arm $20 taetord 8
	       etcd $10 element $20;
	input armcd $ arm & $20. etcd $ element & $20. taetord;
	studyid = "&studyid";
	domain  = "TA";
	datalines;
TUV      TUV 200 mg QD        SCRN Screening            1
TUV      TUV 200 mg QD        TRT  Treatment             2
TUV      TUV 200 mg QD        FU   Follow-Up             3
PLACEBO  Placebo               SCRN Screening            1
PLACEBO  Placebo               TRT  Treatment             2
PLACEBO  Placebo               FU   Follow-Up             3
;
run;

proc compare base=sdtm.ta compare=qc.ta listall;
run;
