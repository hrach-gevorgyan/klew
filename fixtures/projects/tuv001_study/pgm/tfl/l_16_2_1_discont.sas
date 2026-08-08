/*****************************************************************************/
/* l_16_2_1_discont.sas - Listing of Discontinuations                      */
/* ADAM.ADSL -> l_16_2_1_discont.rtf                                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

proc sort data=adam.adsl (where=(eosstt = "DISCONTINUED")) out=work.discont;
	by trt01p usubjid;
run;

ods rtf file="output/listings/l_16_2_1_discont.rtf" style=journal;

title "Listing 16.2.1  Subjects Who Discontinued the Study";

proc report data=work.discont nowd;
	column trt01p usubjid dcsreas eosdt;
	define trt01p  / order "Treatment" format=$trtf.;
	define usubjid / display "Subject";
	define dcsreas  / display "Reason";
	define eosdt     / display "Date" format=date9.;
run;

ods rtf close;
title;
